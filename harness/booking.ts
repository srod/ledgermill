// The journals of `fuzz.ts --booking`: accounts that hold several commodities, each in several lots at costs in two currencies, long
// and now and then short, under every booking method, bought, sold and bought back several postings at a time, with a number or a
// currency left out now and then. A model of what is held (the rules of spec/beancount/lots-and-booking.md) picks postings that book and
// writes cash that balances, and makes a minority of journals invalid on purpose: lots that cannot be taken, a transaction that does not
// balance, a price in another currency than the lot's cost, and a cost whose currency nothing says. The model only steers: bean-check
// decides what is valid. Its own random stream.
//
// Known differences are either counted apart (booking-known.ts) or not written, by the switches below.
import { rng } from "./rng.ts";

/**
 * A lot whose units are left out, with no date in its cost: the reference gives the lot no date, ledgermill the transaction's
 * (probes/booking-units-left-out-undated.beancount), and the reference itself fails on a FIFO sale that has to order it. Off: such a
 * cost always names a date.
 */
const UNITS_LEFT_OUT_UNDATED = false;
/**
 * Units that work out to zero, or so near it that the reference rounds them to `-0.0`: it lists no row or rejects with `Amount is
 * zero`, ledgermill lists `0 BBB` or finds the transaction unbalanced. Off: never written, nor units left out of 0.01.
 */
const UNITS_WORKING_OUT_TO_ZERO = false;
/**
 * Units left out next to a weight ledgermill rounds (units with decimals whose product with the cost or price needs more places
 * than they have, `0.5 AAA {1.25 USD}`): ledgermill works out a wrong quantity. Off: such a transaction is not written.
 */
const UNITS_LEFT_OUT_BESIDE_ROUNDED_WEIGHT = false;
/**
 * A number left out in each of two currencies (a cost in EUR and the cash in USD, say): the reference books it, ledgermill cannot
 * infer a currency. Off: a transaction leaves out one number at most.
 */
const ONE_NUMBER_MISSING_IN_TWO_CURRENCIES = false;
/**
 * A purchase whose cost names a number and no currency (`{2.00} @ 3.00 EUR`): booked, but every later sale from the lot is refused as
 * `inferred-cost`. Off: never written.
 */
const PURCHASE_COST_WITHOUT_CURRENCY = false;

const METHODS = ["STRICT", "STRICT_WITH_SIZE", "FIFO", "LIFO", "HIFO", "NONE"] as const;
type Method = (typeof METHODS)[number];
type Currency = "EUR" | "USD";
const COMMODITIES = ["AAA", "BBB", "CCC"] as const;
/** The currency a commodity is mostly bought in; `CCC` is bought in both. */
const HOME: Record<string, Currency | null> = { AAA: "EUR", BBB: "USD", CCC: null };
/** Costs and prices in cents. */
const COSTS = [100, 125, 200, 250, 300, 700] as const;
const PRICES = [50, 150, 200, 300, 450, 900] as const;
/** Units in hundredths that are not a small whole number. */
const ODD_UNITS = [101, 100, 102, 99, 1, 50, 150, 250] as const;

/** `units` in hundredths, negative for a short lot; `cost` in cents. */
/** `places` are the most decimals a purchase of the lot was written with: a row split off it is shown with those. */
type Lot = { units: number; cost: number; currency: Currency; date: string; label: string | null; places?: number };
/** What is held, by `account commodity`, in the order the lots were first added. */
type Held = Map<string, Lot[]>;
type Form =
  | { kind: "empty" }
  | { kind: "cost"; cost: number; currency: Currency }
  | { kind: "number"; cost: number }
  | { kind: "currency"; currency: Currency }
  | { kind: "date"; date: string }
  | { kind: "label"; label: string };
type Taken = { lot: Lot; units: number };
type Booked = { taken: Taken[] } | { error: "no such lot" | "too many" | "ambiguous" };

const money = (cents: number) => (cents / 100).toFixed(2);
/** An amount in ten thousandths (hundredths of units times cents). */
const amount = (x: number) => (x / 10000).toFixed(x % 100 === 0 ? 2 : 4);
const lotKey = (l: Lot) => `${l.cost} ${l.currency} ${l.date} ${l.label ?? ""}`;
const sum = (lots: readonly Lot[]) => lots.reduce((n, l) => n + Math.abs(l.units), 0);
const clone = (held: Held): Held => new Map([...held].map(([k, lots]) => [k, lots.map((l) => ({ ...l }))]));
const currencies = (lots: readonly Lot[]) => new Set(lots.map((l) => l.currency));

function add(held: Held, key: string, lot: Lot): void {
  const lots = held.get(key) ?? [];
  const same = lots.find((l) => lotKey(l) === lotKey(lot));
  if (same) {
    same.units += lot.units;
    same.places = Math.max(same.places ?? 0, lot.places ?? 0);
  } else lots.push({ ...lot });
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
    case "number":
      return l.cost === f.cost;
    case "currency":
      return l.currency === f.currency;
    case "date":
      return l.date === f.date;
    case "label":
      return l.label === f.label;
  }
};

/** The decimals `units` hundredths need. */
const fewestPlaces = (units: number): number => {
  if (units % 100 === 0) return 0;
  return units % 10 === 0 ? 1 : 2;
};

/** Whether `units` hundredths times `cents` needs more places than the units are written with, when they are written with any. */
function weightRounds(units: number, cents: number, places: number): boolean {
  return places > 0 && (units * cents) % 10 ** (4 - places) !== 0;
}

/** A reduction of `units` against `opposite`, the lots of the other sign in the posting's cost currency. */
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
  /** In hundredths. */
  units: number;
  /** The cost spec as written, or "" for none. */
  cost: string;
  price: number | null;
  /** The currency of the lot's cost, and of the price unless `priceCurrency` says otherwise. */
  currency: Currency;
  priceCurrency?: Currency;
  /** Which number the journal leaves out for the balance to say. */
  leftOut?: "units" | "cost" | "price";
  /** What the posting weighs, in ten thousandths. */
  weight: number;
  /** The units as written, empty when left out. */
  text?: string;
  /** Set when ledgermill would round the weight of one of its lots (`weightRounds`). */
  rounds?: boolean;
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
  const quantity = () => (chance(0.25) ? pick(ODD_UNITS) : 100 * (1 + int(8)));
  /** `units` hundredths with as few decimals as show them, now and then more. */
  const written = (units: number) => {
    const fewest = fewestPlaces(units);
    return (units / 100).toFixed(chance(0.2) ? fewest + int(3 - fewest) : fewest);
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
      const fromElsewhere = option ? "method from the option" : "method by default";
      count(own ? "method from the open directive" : fromElsewhere);
      text += `2026-01-01 open ${account}${own ? ` "${own}"` : ""}\n`;
    }
    text += "2026-01-01 open Assets:Cash\n2026-01-01 open Income:Gains\n\n";
    for (let k = 0, n = int(5); k < n; k++) text += `2026-01-0${1 + int(9)} price ${pick(COMMODITIES)} ${money(pick(PRICES))} ${pick(["EUR", "USD"])}\n`;
    if (chance(0.5)) text += `2026-01-0${1 + int(9)} price USD ${pick(["0.90", "1.10"])} EUR\n`;
    text += "\n";

    const held: Held = new Map();
    const transactions = 5 + int(11);
    // One journal in eight has a transaction that does not balance and no other fault, so that its rows can be compared.
    let unbalancedFrom = chance(0.12) ? 1 + int(transactions - 2) : null;
    const invalid = new Set<number>();
    if (unbalancedFrom === null && chance(0.22)) for (let k = 0, n = 1 + int(2); k < n; k++) invalid.add(1 + int(transactions - 1));
    let meantValid = true;
    let day = 2;
    /** What the unbalanced transaction sold from: the next transaction sells from it again. */
    let followUp: { account: string; commodity: string } | null = null;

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
        if (!v) {
          v = clone(before);
          views.set(currency, v);
        }
        return v;
      };
      const postings: Posting[] = [];
      /** What the postings weigh by currency, in ten thousandths. */
      const weights = new Map<Currency, number>();
      /** The currencies with a number already left out: a second one could not be worked out. */
      const missing = new Set<Currency>();
      let openCosts = 0;
      let openLot = false;
      /** A cost with a number and no currency: next to a cost or a price to work out, it is refused. */
      let numberOnly = false;
      let failing: string | null = null;
      const made: string[] = [];
      let sold = null as { account: string; commodity: string } | null;

      /** `lots` are the parts of the posting, one per lot it reduces. */
      const write = (p: Omit<Posting, "weight">, weight: number, lots: readonly { units: number; cost: number; places?: number }[] = []) => {
        const text = p.leftOut === "units" ? "" : written(p.units);
        const places = text.split(".")[1]?.length ?? 0;
        const price = p.price;
        const rounds =
          text !== "" &&
          // Which of these a row is shown with depends on how the lots were split, so none may round.
          (lots.some((l) => [places, fewestPlaces(l.units), l.places ?? 0].some((shown) => weightRounds(l.units, l.cost, shown))) ||
            (price !== null && weightRounds(p.units, price, places)));
        postings.push({ ...p, text, rounds, weight });
        weights.set(p.currency, (weights.get(p.currency) ?? 0) + weight);
        // A lot whose units are worked out may be shown with two.
        return p.leftOut === "units" ? 2 : places;
      };
      const somePrice = () => (chance(0.35) ? pick(PRICES) : null);
      const canLeaveOut = (currency: Currency) => !missing.has(currency) && (ONE_NUMBER_MISSING_IN_TWO_CURRENCIES || missing.size === 0);

      /**
       * A posting that adds a lot of `sign` in `currency`, if nothing of the other sign would make it a reduction. With its units left
       * out it adds a lot whatever is held.
       */
      const addLot = (account: string, commodity: string, currency: Currency, sign: 1 | -1): boolean => {
        const key = `${account} ${commodity}`;
        const none = methods.get(account) === "NONE";
        const unitsLeftOut = t > 0 && chance(0.1) && canLeaveOut(currency);
        if (!none && !unitsLeftOut && (view(currency).get(key) ?? []).some((l) => Math.sign(l.units) !== sign)) return false;
        let units = sign * quantity();
        if (unitsLeftOut && !UNITS_WORKING_OUT_TO_ZERO && Math.abs(units) === 1) units = sign * 100;
        if (unitsLeftOut && UNITS_WORKING_OUT_TO_ZERO && chance(0.3)) units = 0;
        const cost = pick(COSTS);
        let lotDate = date;
        let label: string | null = null;
        let price = somePrice();
        let spec: string;
        let leftOut: Posting["leftOut"];
        if (unitsLeftOut) {
          const roll = r();
          if (roll < 0.3) label = `l${int(4)}`;
          if (!UNITS_LEFT_OUT_UNDATED || roll < 0.5) lotDate = `2026-01-0${1 + int(day)}`;
          const dated = !UNITS_LEFT_OUT_UNDATED || roll < 0.5 ? `, ${lotDate}` : "";
          spec = `{${money(cost)} ${currency}${dated}${label === null ? "" : `, "${label}"`}}`;
          // A lot with the same cost, date and label would net against this one.
          if ((view(currency).get(key) ?? []).some((l) => lotKey(l) === lotKey({ units, cost, currency, date: lotDate, label }))) return false;
          price = null;
          leftOut = "units";
          made.push(sign > 0 ? "units left out, long" : "units left out, short");
        } else if (openCosts === 0 && !numberOnly && canLeaveOut(currency) && chance(0.06)) {
          // The cash is written, so the reference works the cost out. `{}` needs the price to name the currency.
          // A label of its own: a cost worked out may have other places than the same cost written, and in a merged lot the
          // reference shows those of the last purchase, ledgermill those of the first.
          label = `w${t}-${postings.length}`;
          spec = price !== null && chance(0.5) ? `{"${label}"}` : `{${currency}, "${label}"}`;
          openCosts++;
          openLot = true;
          leftOut = "cost";
          made.push("cost number left out on a new lot", spec.startsWith('{"') ? 'cost {"label"}' : "cost {CUR}");
        } else if (PURCHASE_COST_WITHOUT_CURRENCY && chance(0.1)) {
          price ??= pick(PRICES);
          spec = `{${money(cost)}}`;
          made.push("cost currency left out on a new lot");
        } else {
          const roll = r();
          if (roll < 0.15) {
            lotDate = `2026-01-0${1 + int(day)}`;
            spec = `{${money(cost)} ${currency}, ${lotDate}}`;
          } else if (roll < 0.3) {
            label = `l${int(4)}`;
            spec = `{${money(cost)} ${currency}, "${label}"}`;
          } else spec = `{${money(cost)} ${currency}}`;
          made.push("cost {COST CUR}");
        }
        if (leftOut) missing.add(currency);
        const lot = { units, cost, currency, date: lotDate, label };
        const places = write({ account, commodity, units, cost: spec, price, currency, leftOut }, units * cost, leftOut ? [] : [{ units, cost }]);
        add(after, key, { ...lot, places });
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
        const sign = Math.sign(target.units);
        const opposite = (view(currency).get(key) ?? []).filter((l) => Math.sign(l.units) === sign && l.currency === currency);
        if (opposite.length === 0) return null;
        const lot = pick(opposite);
        // A second cost without a number next to a new lot's is refused.
        const open = !openLot && !numberOnly;
        const forms: Form[] = [{ kind: "cost", cost: lot.cost, currency }];
        if (openCosts === 0 && chance(0.15)) forms.push({ kind: "number", cost: lot.cost });
        if (open) forms.push({ kind: "currency", currency }, { kind: "empty" }, { kind: "empty" }, { kind: "date", date: lot.date });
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
            if (wrong) need = chance(0.4) ? total + pick([1, 100, 200]) : 1 + int(Math.max(1, total));
            else if (total === 0) break;
            else if (all) need = total;
            else if (chance(0.15)) need = total - pick([1, 1, 2, 10]);
            else if (chance(0.2)) need = Math.abs(pick(found).units);
            else need = total >= 100 && chance(0.8) ? 100 * (1 + int(Math.floor(total / 100))) : 1 + int(total);
            if (need <= 0) continue;
            const units = -sign * need;
            const booked = book(opposite, units, form, method);
            if ("error" in booked !== wrong) continue;
            const price = somePrice();
            const spec = {
              empty: "{}",
              cost: form.kind === "cost" ? `{${money(form.cost)} ${form.currency}}` : "",
              number: form.kind === "number" ? `{${money(form.cost)}}` : "",
              currency: `{${currency}}`,
              date: form.kind === "date" ? `{${form.date}}` : "",
              label: form.kind === "label" ? `{"${form.label}"}` : "",
            }[form.kind];
            if (form.kind === "number") numberOnly = true;
            else if (form.kind !== "cost") openCosts++;
            if ("error" in booked) {
              write({ account, commodity, units, cost: spec, price, currency }, units * lot.cost);
              failing = booked.error;
              return { currency, sign };
            }
            // Read before the lots are reduced in place.
            const everything = need === sum(opposite);
            const close = !everything && sum(opposite) - need <= 10;
            let weight = 0;
            const parts: { units: number; cost: number; places?: number }[] = [];
            for (const taken of booked.taken) {
              const back = { ...taken.lot, units: -sign * taken.units };
              weight += back.units * back.cost;
              parts.push({ units: back.units, cost: back.cost, places: back.places });
              add(view(currency), key, { ...back });
              add(after, key, back);
            }
            write({ account, commodity, units, cost: spec, price, currency }, weight, parts);
            made.push(
              { empty: "cost {}", cost: "cost {COST CUR}", number: "cost {COST}", currency: "cost {CUR}", date: "cost {DATE}", label: 'cost {"label"}' }[form.kind],
            );
            const side = sign > 0 ? "sale" : "buy-back";
            if (booked.taken.length > 1) made.push(`${side} over several lots`);
            else if (booked.taken[0]?.lot.units !== 0) made.push(`${side} of part of a lot`);
            if (everything) made.push(`${side} of everything`);
            if (close) made.push(`${side} of close to everything`);
            if (currencies(before.get(key) ?? []).size > 1 && !/EUR|USD/.test(spec)) made.push("no cost currency over lots in two");
            sold = { account, commodity };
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
        if (followUp) reduce(followUp.account, followUp.commodity, chance(0.3), false);
        followUp = null;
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
        // Units with a price whose number is left out, and no cost. Next to a cost without a number it is refused (`inferred-price`).
        const currency = pick(["EUR", "USD"] as const);
        if (openCosts === 0 && !numberOnly && canLeaveOut(currency) && chance(0.06)) {
          const units = -quantity();
          missing.add(currency);
          write({ account: "Assets:Cash", commodity: "CHF", units, cost: "", price: pick(PRICES), currency, leftOut: "price" }, 0);
          const last = postings[postings.length - 1] as Posting;
          last.weight = units * (last.price as number);
          weights.set(currency, (weights.get(currency) ?? 0) + last.weight);
          made.push("price number left out");
        }
      }
      if (postings.length === 0) continue;
      if (!UNITS_LEFT_OUT_BESIDE_ROUNDED_WEIGHT && postings.some((p) => p.leftOut === "units") && postings.some((p) => p.rounds)) continue;

      const unbalanced = unbalancedFrom !== null && t >= unbalancedFrom && sold !== null && missing.size === 0 && failing === null;
      // A number that is left out is worked out from the cash, so the cash is written.
      const style = missing.size > 0 || unbalanced ? "written" : pick(["written", "written", "elided", "gain"] as const);

      if (fault === "price currency") {
        const priced = postings.filter((p) => /EUR|USD/.test(p.cost) && !p.leftOut);
        if (priced.length > 0) {
          const p = pick(priced);
          p.price = pick(PRICES);
          p.priceCurrency = p.currency === "EUR" ? "USD" : "EUR";
          failing = "price in another currency";
        }
      }
      // A cost that names no currency takes it from the price or from the one cost currency the account holds; one such posting alone
      // may also take the one currency the written amounts are in. Else the reference cannot tell what the posting is.
      const unknown = postings.filter((p) => {
        if (p.cost === "" || p.price !== null || /EUR|USD/.test(p.cost)) return false;
        const inAccount = new Set([...before].flatMap(([k, lots]) => (k.startsWith(`${p.account} `) ? lots.map((l) => l.currency) : [])));
        return inAccount.size !== 1;
      });
      if (unknown.length > 1 || (unknown.length === 1 && (style === "elided" || weights.size !== 1))) {
        if (fault === "no cost currency") failing = "no currency to infer";
        else for (const p of unknown) p.price = pick(PRICES);
      }
      /** What the prices say the postings bring, by currency. */
      const proceeds = new Map<Currency, number>();
      for (const p of postings) proceeds.set(p.currency, (proceeds.get(p.currency) ?? 0) + (p.price === null ? p.weight : p.units * p.price));

      let body = `${date} * "t${t}"\n`;
      for (const p of postings) {
        const units = p.text ? `${p.text} ` : "";
        const at = p.priceCurrency ?? p.currency;
        let price = p.price === null ? "" : ` @ ${money(p.price)} ${at}`;
        if (p.leftOut === "price") price = ` @ ${at}`;
        body += `  ${p.account}  ${units}${p.commodity}${p.cost === "" ? "" : ` ${p.cost}`}${price}\n`;
      }
      if (style === "elided") body += "  Assets:Cash\n";
      else if (style === "written") {
        // With two currencies, the cash of one of them may be left out too.
        const open = [...weights.keys()].filter((c) => !missing.has(c));
        const room = ONE_NUMBER_MISSING_IN_TWO_CURRENCIES || missing.size === 0;
        const leftOut = !unbalanced && room && weights.size > 1 && open.length > 0 && chance(0.08) ? pick(open) : null;
        if (leftOut) made.push("cash of one of two currencies left out");
        let off = unbalanced ? pick([-5, -2, -1, 1, 3]) * 10000 : 0;
        for (const [c, w] of weights) {
          body += `  Assets:Cash  ${c === leftOut ? "" : `${amount(off - w)} `}${c}\n`;
          off = 0;
        }
      } else {
        for (const [c, p] of proceeds) body += `  Assets:Cash  ${amount(-p)} ${c}\n`;
        body += "  Income:Gains\n";
      }
      text += `${body}\n`;

      if (failing !== null) {
        meantValid = false;
        count(`invalid: ${failing}`);
        continue;
      }
      // A transaction that does not balance is booked all the same.
      if (unbalanced) {
        meantValid = false;
        unbalancedFrom = null;
        followUp = sold;
        count("invalid: does not balance");
      }
      held.clear();
      for (const [k, lots] of after) held.set(k, lots);
      for (const shape of made) count(shape);
      count({ written: "cash written", elided: "cash left out", gain: "gain left out" }[style]);
      if (postings.some((p) => p.price !== null)) count("with a price");
      if (postings.some((p) => p.units % 100 !== 0)) count("units with decimals");
      if (new Set(postings.map((p) => p.commodity)).size > 1) count("several commodities in a transaction");
      if (weights.size > 1) count("two cost currencies in a transaction");
    }
    if (meantValid) meantValidJournals++;
    return { text, used: ["EUR", "USD", ...COMMODITIES, "CHF"], meantValid };
  }

  const summary = () =>
    `  booking journals: ${journals}, ${meantValidJournals} meant to be valid; shapes as times (journals): ${[...shapes]
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([shape, s]) => `${shape} ${s.times} (${s.journals})`)
      .join(", ")}`;

  return { journal, summary };
}
