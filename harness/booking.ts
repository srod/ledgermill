// The journals of `fuzz.ts --booking`: accounts that hold several commodities, each in several lots at costs in two currencies, long
// and now and then short, under every booking method, bought, sold and bought back several postings at a time. A model of what is held
// (the rules of spec/beancount/lots-and-booking.md) picks postings that book and writes cash that balances, and makes a minority of
// journals invalid on purpose: lots that cannot be taken, a price in another currency than the lot's cost, and a cost whose
// currency nothing says. The model only steers: bean-check decides what is valid. Its own random stream.
//
// Known differences, checked by hand and out of scope, which these journals avoid:
// - a cost that names no currency (`{}`, `{DATE}`, `{"label"}`) on a commodity held at costs in two currencies: ledgermill refuses it
//   (`several-cost-currencies-match`, `ambiguous-lot-match`), the reference takes the lots of the currency the posting balances in.
//   Set OPEN_COST_ACROSS_CURRENCIES to write them;
// - two open costs in one transaction, one of them on a posting that adds a lot: refused as `unsupported-syntax`;
// - a cost worked out next to a sale whose cost is written with fewer places than the lot's: every cost here has two places.
import { rng } from "./rng.ts";

const OPEN_COST_ACROSS_CURRENCIES = false;

const METHODS = ["STRICT", "STRICT_WITH_SIZE", "FIFO", "LIFO", "HIFO", "NONE"] as const;
type Method = (typeof METHODS)[number];
type Currency = "EUR" | "USD";
const COMMODITIES = ["AAA", "BBB", "CCC"] as const;
/** The currency a commodity is mostly bought in; `CCC` is bought in both. */
const HOME: Record<string, Currency | null> = { AAA: "EUR", BBB: "USD", CCC: null };
/** Costs and prices in cents. */
const COSTS = [100, 125, 200, 250, 300, 700] as const;
const PRICES = [50, 150, 200, 300, 450, 900] as const;

/** `units` is negative for a short lot; `cost` is in cents. */
type Lot = { units: number; cost: number; currency: Currency; date: string; label: string | null };
/** What is held, by `account commodity`, in the order the lots were first added. */
type Held = Map<string, Lot[]>;
type Form =
  | { kind: "empty" }
  | { kind: "cost"; cost: number; currency: Currency }
  | { kind: "currency"; currency: Currency }
  | { kind: "date"; date: string }
  | { kind: "label"; label: string };
type Taken = { lot: Lot; units: number };
type Booked = { taken: Taken[] } | { error: "no such lot" | "too many" | "ambiguous" };

const money = (cents: number) => (cents / 100).toFixed(2);
const lotKey = (l: Lot) => `${l.cost} ${l.currency} ${l.date} ${l.label ?? ""}`;
const sum = (lots: readonly Lot[]) => lots.reduce((n, l) => n + Math.abs(l.units), 0);
const clone = (held: Held): Held => new Map([...held].map(([k, lots]) => [k, lots.map((l) => ({ ...l }))]));
const currencies = (lots: readonly Lot[]) => new Set(lots.map((l) => l.currency));

function add(held: Held, key: string, lot: Lot): void {
  const lots = held.get(key) ?? [];
  const same = lots.find((l) => lotKey(l) === lotKey(lot));
  if (same) same.units += lot.units;
  else lots.push({ ...lot });
  held.set(
    key,
    lots.filter((l) => l.units !== 0),
  );
}

const matches = (l: Lot, f: Form): boolean => {
  switch (f.kind) {
    case "empty":
      return true;
    case "cost":
      return l.cost === f.cost && l.currency === f.currency;
    case "currency":
      return l.currency === f.currency;
    case "date":
      return l.date === f.date;
    case "label":
      return l.label === f.label;
  }
};

/** A reduction of `units` against `opposite`, the lots of the other sign. */
function book(opposite: readonly Lot[], units: number, form: Form, method: Method): Booked {
  const found = opposite.filter((l) => matches(l, form));
  if (found.length === 0) return { error: "no such lot" };
  const need = Math.abs(units);
  const total = sum(found);
  const take = (lots: readonly Lot[]): Booked => {
    const taken: Taken[] = [];
    let left = need;
    for (const lot of lots) {
      if (left === 0) break;
      const n = Math.min(left, Math.abs(lot.units));
      taken.push({ lot, units: n });
      left -= n;
    }
    return { taken };
  };
  if (method === "STRICT" || method === "STRICT_WITH_SIZE") {
    if (found.length === 1 || total === need) return need <= total ? take(found) : { error: "too many" };
    const sized = method === "STRICT_WITH_SIZE" ? found.find((l) => Math.abs(l.units) === need) : undefined;
    return sized ? take([sized]) : { error: "ambiguous" };
  }
  if (need > total) return { error: "too many" };
  // Lots that tie stay in the order they were added, in both directions.
  if (method === "FIFO") return take([...found].sort((a, b) => a.date.localeCompare(b.date)));
  if (method === "LIFO") return take([...found].sort((a, b) => b.date.localeCompare(a.date)));
  return take([...found].sort((a, b) => b.cost - a.cost));
}

type Posting = {
  account: string;
  commodity: string;
  units: number;
  cost: string;
  price: number | null;
  /** The currency of the lot's cost, and of the price unless `priceCurrency` says otherwise. */
  currency: Currency;
  priceCurrency?: Currency;
  /** What the posting weighs, in cents. */
  weight: number;
};

export type BookingJournal = { text: string; used: string[]; meantValid: boolean };

export function bookingFuzzer(seed: number): { journal: () => BookingJournal; summary: () => string } {
  const r = rng(seed ^ 0x6b8b4567);
  const int = (n: number) => Math.floor(r() * n);
  const pick = <T>(xs: readonly T[]): T => xs[int(xs.length)] as T;
  const chance = (p: number) => r() < p;
  const shuffled = <T>(xs: readonly T[]): T[] => {
    const out = [...xs];
    for (let k = out.length - 1; k > 0; k--) {
      const j = int(k + 1);
      [out[k], out[j]] = [out[j] as T, out[k] as T];
    }
    return out;
  };

  const shapes = new Map<string, { times: number; journals: number }>();
  let journals = 0;
  let meantValidJournals = 0;

  function journal(): BookingJournal {
    journals++;
    const seen = new Set<string>();
    const count = (shape: string) => {
      const s = shapes.get(shape) ?? { times: 0, journals: 0 };
      s.times++;
      if (!seen.has(shape)) s.journals++;
      seen.add(shape);
      shapes.set(shape, s);
    };

    const accounts = chance(0.5) ? ["Assets:S1"] : ["Assets:S1", "Assets:S2"];
    const option = chance(0.6) ? pick(METHODS) : null;
    const methods = new Map<string, Method>();
    let text = option ? `option "booking_method" "${option}"\n` : "";
    for (const account of accounts) {
      const own = chance(0.5) ? pick(METHODS) : null;
      const method = own ?? option ?? "STRICT";
      methods.set(account, method);
      count(`method ${method}`);
      count(own ? "method from the open directive" : option ? "method from the option" : "method by default");
      text += `2026-01-01 open ${account}${own ? ` "${own}"` : ""}\n`;
    }
    text += "2026-01-01 open Assets:Cash\n2026-01-01 open Income:Gains\n\n";
    for (let k = 0, n = int(5); k < n; k++) text += `2026-01-0${1 + int(9)} price ${pick(COMMODITIES)} ${money(pick(PRICES))} ${pick(["EUR", "USD"])}\n`;
    if (chance(0.5)) text += `2026-01-0${1 + int(9)} price USD ${pick(["0.90", "1.10"])} EUR\n`;
    text += "\n";

    const held: Held = new Map();
    const transactions = 5 + int(11);
    const invalid = new Set<number>();
    if (chance(0.3)) for (let k = 0, n = 1 + int(2); k < n; k++) invalid.add(1 + int(transactions - 1));
    let meantValid = true;
    let day = 2;

    for (let t = 0; t < transactions; t++) {
      if (chance((9 - day) / Math.max(1, transactions - t))) day = Math.min(9, day + 1);
      const date = `2026-01-0${day}`;
      // Each currency of a transaction is booked on its own: it sees what was held before and what its own postings took. A lot added
      // by the transaction is not there to be reduced by it.
      const before = clone(held);
      const after = clone(held);
      const views = new Map<Currency, Held>();
      const view = (currency: Currency): Held => {
        let v = views.get(currency);
        if (!v) views.set(currency, (v = clone(before)));
        return v;
      };
      const postings: Posting[] = [];
      /** What the postings weigh by currency, in cents. */
      const weights = new Map<Currency, number>();
      let openCosts = 0;
      let openLot = false;
      let failing: string | null = null;
      const made: string[] = [];

      const write = (p: Omit<Posting, "weight">, weight: number) => {
        postings.push({ ...p, weight });
        weights.set(p.currency, (weights.get(p.currency) ?? 0) + weight);
      };
      const somePrice = () => (chance(0.35) ? pick(PRICES) : null);

      /** May a cost that names no currency be written here? */
      const noCurrencyAllowed = (key: string, currency: Currency) =>
        OPEN_COST_ACROSS_CURRENCIES || [before, view(currency), after].every((h) => (h.get(key) ?? []).every((l) => l.currency === currency));

      /** A posting that adds a lot of `sign` in `currency`, if nothing of the other sign would make it a reduction. */
      const addLot = (account: string, commodity: string, currency: Currency, sign: 1 | -1): boolean => {
        const key = `${account} ${commodity}`;
        const none = methods.get(account) === "NONE";
        if (!none && (view(currency).get(key) ?? []).some((l) => Math.sign(l.units) !== sign)) return false;
        // A lot in a second currency would make a cost already written without one match across currencies.
        const unnamed = postings.some((p) => p.account === account && p.commodity === commodity && p.currency !== currency && !/EUR|USD/.test(p.cost));
        if (unnamed && !OPEN_COST_ACROSS_CURRENCIES) return false;
        const units = sign * (1 + int(8));
        const cost = pick(COSTS);
        let lotDate = date;
        let label: string | null = null;
        const price = somePrice();
        let written: string;
        if (openCosts === 0 && chance(0.06)) {
          // The cash is written, so the reference works the cost out. `{}` needs the price to name the currency.
          written = price !== null && noCurrencyAllowed(key, currency) && chance(0.5) ? "{}" : `{${currency}}`;
          openCosts++;
          openLot = true;
          made.push("open cost on a new lot", written === "{}" ? "cost {}" : "cost {CUR}");
        } else {
          const roll = r();
          if (roll < 0.15) {
            lotDate = `2026-01-0${1 + int(day)}`;
            written = `{${money(cost)} ${currency}, ${lotDate}}`;
          } else if (roll < 0.3) {
            label = `l${int(4)}`;
            written = `{${money(cost)} ${currency}, "${label}"}`;
          } else written = `{${money(cost)} ${currency}}`;
          made.push("cost {COST CUR}");
        }
        const lot = { units, cost, currency, date: lotDate, label };
        add(after, key, lot);
        write({ account, commodity, units, cost: written, price, currency }, units * cost);
        made.push(sign > 0 ? "buy" : "short sale");
        return true;
      };

      /**
       * A reduction of the lots of `account commodity`: of everything (`all`) or some of it. With `wrong`, one that must not book.
       * Returns the currency and the sign of the lots reduced.
       */
      const reduce = (account: string, commodity: string, all: boolean, wrong: boolean): { currency: Currency; sign: number } | null => {
        const key = `${account} ${commodity}`;
        const method = methods.get(account) as Method;
        if (method === "NONE") return null;
        const lots = before.get(key) ?? [];
        if (lots.length === 0) return null;
        const target = pick(lots);
        const currency = target.currency;
        const now = view(currency).get(key) ?? [];
        const sign = Math.sign(target.units);
        const opposite = now.filter((l) => Math.sign(l.units) === sign);
        if (opposite.length === 0) return null;
        const inCurrency = opposite.filter((l) => l.currency === currency);
        if (inCurrency.length === 0) return null;
        const lot = pick(inCurrency);
        const open = openLot ? false : noCurrencyAllowed(key, currency);
        const forms: Form[] = [{ kind: "cost", cost: lot.cost, currency: lot.currency }];
        if (!openLot) forms.push({ kind: "currency", currency });
        if (open) forms.push({ kind: "empty" }, { kind: "empty" }, { kind: "date", date: lot.date });
        if (open && lot.label !== null) forms.push({ kind: "label", label: lot.label });
        if (wrong) {
          forms.push({ kind: "cost", cost: 999, currency });
          if (open) forms.push({ kind: "label", label: "nope" }, { kind: "date", date: "2025-06-01" });
        }
        for (const form of shuffled(forms)) {
          const found = opposite.filter((l) => matches(l, form));
          const total = sum(found);
          for (let attempt = 0; attempt < 4; attempt++) {
            let need: number;
            if (wrong) need = chance(0.4) ? total + 1 + int(3) : 1 + int(Math.max(1, total));
            else if (total === 0) break;
            else if (all) need = total;
            else need = chance(0.2) ? Math.abs(pick(found).units) : 1 + int(total);
            const units = -sign * need;
            const booked = book(opposite, units, form, method);
            if ("error" in booked !== wrong) continue;
            const price = somePrice();
            const written = {
              empty: "{}",
              cost: form.kind === "cost" ? `{${money(form.cost)} ${form.currency}}` : "",
              currency: `{${currency}}`,
              date: form.kind === "date" ? `{${form.date}}` : "",
              label: form.kind === "label" ? `{"${form.label}"}` : "",
            }[form.kind];
            if (form.kind !== "cost") openCosts++;
            if ("error" in booked) {
              write({ account, commodity, units, cost: written, price, currency }, units * lot.cost);
              failing = booked.error;
              return { currency, sign };
            }
            // Read before the lots are reduced in place.
            const everything = need === sum(opposite);
            let weight = 0;
            for (const taken of booked.taken) {
              const back = { ...taken.lot, units: -sign * taken.units };
              weight += back.units * back.cost;
              add(view(currency), key, { ...back });
              add(after, key, back);
            }
            write({ account, commodity, units, cost: written, price, currency }, weight);
            made.push({ empty: "cost {}", cost: "cost {COST CUR}", currency: "cost {CUR}", date: "cost {DATE}", label: 'cost {"label"}' }[form.kind]);
            const side = sign > 0 ? "sale" : "buy-back";
            if (booked.taken.length > 1) made.push(`${side} over several lots`);
            else if (booked.taken[0]?.lot.units !== 0) made.push(`${side} of part of a lot`);
            if (everything) made.push(`${side} of everything`);
            return { currency, sign };
          }
        }
        return null;
      };

      const fault = invalid.has(t) ? pick(["lots", "lots", "lots", "lots", "lots", "lots", "price currency", "no cost currency"] as const) : null;
      const wrong = fault === "lots";
      if (t === 0) {
        for (const account of accounts)
          for (const commodity of shuffled(COMMODITIES).slice(0, 2 + int(2))) {
            const home = HOME[commodity] as Currency | null;
            const short = chance(0.12);
            for (let k = 0, n = 2 + int(3); k < n; k++) {
              const currency = home === null || chance(0.08) ? pick(["EUR", "USD"] as const) : home;
              addLot(account, commodity, currency, short ? -1 : 1);
            }
          }
      } else {
        const actions = 1 + int(3);
        for (let tries = 0, done = 0; done < actions && tries < 20; tries++) {
          const account = pick(accounts);
          const commodity = pick(COMMODITIES);
          const key = `${account} ${commodity}`;
          const home = HOME[commodity] as Currency | null;
          const currency = home === null || chance(0.08) ? pick(["EUR", "USD"] as const) : home;
          if (wrong && failing === null) {
            if (reduce(account, commodity, false, true)) done++;
            continue;
          }
          const roll = r();
          if (roll < 0.18) done += addLot(account, commodity, currency, 1) ? 1 : 0;
          else if (roll < 0.28) done += addLot(account, commodity, currency, -1) ? 1 : 0;
          else if (roll < 0.62) done += reduce(account, commodity, false, false) ? 1 : 0;
          else if (roll < 0.76) done += reduce(account, commodity, true, false) ? 1 : 0;
          else {
            // Everything, then more of the same: a lot of the other sign. Only for one currency, else lots are left to reduce.
            if (currencies(before.get(key) ?? []).size !== 1) continue;
            const out = reduce(account, commodity, true, false);
            if (!out) continue;
            done++;
            const left = view(out.currency).get(key) ?? [];
            if (left.length === 0 && addLot(account, commodity, out.currency, out.sign > 0 ? -1 : 1)) {
              made.push("more after selling out, in one transaction");
              done++;
            }
          }
        }
      }
      if (postings.length === 0) continue;

      // An open cost on a new lot is worked out from the cash, so the cash is written.
      const style = openLot ? "written" : pick(["written", "written", "elided", "gain"] as const);

      if (fault === "price currency") {
        const p = pick(postings);
        p.price = pick(PRICES);
        p.priceCurrency = p.currency === "EUR" ? "USD" : "EUR";
        failing = "price in another currency";
      }
      // A cost that names no currency takes it from the price or from the one cost currency the account holds; one such posting alone
      // may also take the one currency the written amounts are in. Else the reference cannot tell what the posting is.
      const unknown = postings.filter((p) => {
        if (p.price !== null || /EUR|USD/.test(p.cost)) return false;
        const inAccount = new Set([...before].flatMap(([k, lots]) => (k.startsWith(`${p.account} `) ? lots.map((l) => l.currency) : [])));
        return inAccount.size !== 1;
      });
      if (unknown.length > 1 || (unknown.length === 1 && (style === "elided" || weights.size !== 1))) {
        if (fault === "no cost currency") failing = "no currency to infer";
        else for (const p of unknown) p.price = pick(PRICES);
      }
      /** What the prices say the postings bring, by currency, in cents. */
      const proceeds = new Map<Currency, number>();
      for (const p of postings) proceeds.set(p.currency, (proceeds.get(p.currency) ?? 0) + (p.price === null ? p.weight : p.units * p.price));

      let body = `${date} * "t${t}"\n`;
      for (const p of postings) {
        const price = p.price === null ? "" : ` @ ${money(p.price)} ${p.priceCurrency ?? p.currency}`;
        body += `  ${p.account}  ${p.units} ${p.commodity} ${p.cost}${price}\n`;
      }
      if (style === "elided") body += "  Assets:Cash\n";
      else if (style === "written") for (const [c, w] of weights) body += `  Assets:Cash  ${money(-w)} ${c}\n`;
      else {
        for (const [c, p] of proceeds) body += `  Assets:Cash  ${money(-p)} ${c}\n`;
        body += "  Income:Gains\n";
      }
      text += `${body}\n`;

      if (failing !== null) {
        meantValid = false;
        count(`invalid: ${failing}`);
        continue;
      }
      held.clear();
      for (const [k, lots] of after) held.set(k, lots);
      for (const shape of made) count(shape);
      count({ written: "cash written", elided: "cash left out", gain: "gain left out" }[style]);
      if (postings.some((p) => p.price !== null)) count("with a price");
      if (new Set(postings.map((p) => p.commodity)).size > 1) count("several commodities in a transaction");
      if (weights.size > 1) count("two cost currencies in a transaction");
    }
    if (meantValid) meantValidJournals++;
    return { text, used: ["EUR", "USD", ...COMMODITIES], meantValid };
  }

  const summary = () =>
    `  booking journals: ${journals}, ${meantValidJournals} meant to be valid; shapes as times (journals): ${[...shapes]
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([shape, s]) => `${shape} ${s.times} (${s.journals})`)
      .join(", ")}`;

  return { journal, summary };
}
