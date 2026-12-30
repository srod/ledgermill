// The journals of `fuzz.ts --booking`: accounts that hold several commodities, each in several lots at costs in two currencies, long,
// short and now and then both, under every booking method, bought, sold and bought back several postings at a time, with numbers or a
// currency left out now and then, in one currency group or several, and figures far below 0.1 and totals that don't divide beside round
// ones. A model of what is held (the rules of
// spec/beancount/lots-and-booking.md) picks postings that book and writes cash that balances, and makes a minority of journals invalid on
// purpose: lots that cannot be taken, a transaction that does not balance, no units at a cost, a price in another currency than the
// lot's cost, a cost whose currency nothing says, a negative cost, too many numbers left out, or two of these in two currencies. The model
// only steers: bean-check decides what is valid. Its own random stream.
//
// Known differences are counted apart (booking-known.ts).
import { rng } from "./rng.ts";

const METHODS = ["STRICT", "STRICT_WITH_SIZE", "FIFO", "LIFO", "HIFO", "NONE"] as const;
type Method = (typeof METHODS)[number];
/** Lots cost `EUR` or `USD`; `GBP` is only ever plain cash, a third currency group. */
type Currency = "EUR" | "USD" | "GBP";
const COST_CURRENCIES = ["EUR", "USD"] as const;
const COMMODITIES = ["AAA", "BBB", "CCC"] as const;
/** The currency a commodity is mostly bought in; `CCC` is bought in both. */
const HOME: Record<string, Currency | null> = { AAA: "EUR", BBB: "USD", CCC: null };
/** Costs, prices and totals are in units of 1e-8, weights (units times one of them) in units of 1e-10. */
const ONE = 100_000_000;
/** The last three are far below 0.1: 0.0067, 0.00000123 and 0.033. */
const COSTS = [ONE, 1.25 * ONE, 2 * ONE, 2.5 * ONE, 3 * ONE, 7 * ONE, 670_000, 123, 3_300_000] as const;
const PRICES = [0.5 * ONE, 1.5 * ONE, 2 * ONE, 3 * ONE, 4.5 * ONE, 9 * ONE, 670_000, 123, 9_100_000] as const;
/** Totals for `{{ }}` and `@@`, most of which few units divide. */
const TOTALS = [ONE, 7 * ONE, 10 * ONE, 20 * ONE, 100 * ONE, 0.02 * ONE] as const;
/** Units in hundredths that are not a small whole number. */
const ODD_UNITS = [101, 100, 102, 99, 1, 50, 150, 250] as const;

/** `units` in hundredths, not an integer after units left out which don't divide, negative for a short lot; `cost` per unit, not an integer when a total or a cost worked out doesn't divide. */
type Lot = { units: number; cost: number; currency: Currency; date: string | null; label: string | null };
/** What is held, by `account commodity`, in the order the lots were first added. */
type Held = Map<string, Lot[]>;
type Form =
  | { kind: "empty" }
  | { kind: "cost"; cost: number; currency: Currency }
  | { kind: "number"; cost: number }
  | { kind: "currency"; currency: Currency }
  | { kind: "date"; date: string }
  | { kind: "label"; label: string };
/** `delta` is what the posting changes the lot by. */
type Taken = { lot: Lot; delta: number };
type Booked = { taken: Taken[] } | { error: "no such lot" | "too many" | "ambiguous" | "undated lot ordering" };

/** With two decimals at least. */
const decimal = (x: number, places: number) => x.toFixed(places).replace(/(\.\d\d\d*?)0+$/, "$1");
const money = (x: number) => decimal(x / ONE, 8);
/** A weight. One that comes from a figure that doesn't divide is written to the cent, within the tolerance. */
const amount = (x: number) => (Number.isInteger(x) ? decimal(x / (100 * ONE), 10) : (x / (100 * ONE)).toFixed(2));
const lotKey = (l: Lot) => JSON.stringify([l.cost, l.currency, l.date, l.label]);
const hasDate = (lot: Lot): lot is Lot & { date: string } => lot.date !== null;
const sum = (lots: readonly Lot[]) => lots.reduce((n, l) => n + Math.abs(l.units), 0);
const clone = (held: Held): Held => new Map([...held].map(([k, lots]) => [k, lots.map((l) => ({ ...l }))]));
const currencies = (lots: readonly Lot[]) => new Set(lots.map((l) => l.currency));
const bothSigns = (lots: readonly Lot[]) => new Set(lots.map((l) => Math.sign(l.units))).size > 1;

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
/** The decimals a number is written with. */
const places = (text = "") => text.split(".")[1]?.length ?? 0;

/** The reference only needs comparable dates when there is more than one candidate. */
function dateOrder(lots: readonly Lot[], newestFirst = false): readonly Lot[] | null {
  if (lots.length < 2) return lots;
  if (!lots.every(hasDate)) return null;
  return [...lots].sort((a, b) => (newestFirst ? b.date.localeCompare(a.date) : a.date.localeCompare(b.date)));
}

/**
 * A posting of `units` that reduces, against `lots`, all those of the account and commodity in its cost currency. STRICT matches lots of
 * both signs, so it may add to one of them; the ordered methods only take from those of the other sign.
 */
function book(lots: readonly Lot[], units: number, form: Form, method: Exclude<Method, "NONE">): Booked {
  const strict = method === "STRICT" || method === "STRICT_WITH_SIZE";
  const matching = lots.filter((l) => matches(l, form));
  // FIFO and LIFO order all matches before checking sign or available units.
  const ordered = method === "FIFO" || method === "LIFO" ? dateOrder(matching, method === "LIFO") : matching;
  if (!ordered) return { error: "undated lot ordering" };
  const found = strict ? ordered : ordered.filter((l) => Math.sign(l.units) !== Math.sign(units));
  const [first] = found;
  if (!first) return { error: "no such lot" };
  const need = Math.abs(units);
  const take = (candidates: readonly Lot[]): Booked => {
    const taken: Taken[] = [];
    let left = need;
    for (const lot of candidates) {
      if (left === 0) break;
      const n = Math.min(left, Math.abs(lot.units));
      taken.push({ lot, delta: Math.sign(units) * n });
      left -= n;
    }
    return { taken };
  };
  if (strict) {
    if (found.length === 1) return need <= Math.abs(first.units) ? take(found) : { error: "too many" };
    // Everything that matches, whatever its sign.
    if (found.reduce((n, l) => n + l.units, 0) === -units) return { taken: found.map((lot) => ({ lot, delta: -lot.units })) };
    if (method === "STRICT_WITH_SIZE") {
      const sized = dateOrder(found.filter((l) => l.units === -units));
      if (!sized) return { error: "undated lot ordering" };
      if (sized.length > 0) return take(sized);
    }
    return { error: need > sum(found) ? "too many" : "ambiguous" };
  }
  if (need > sum(found)) return { error: "too many" };
  return take(method === "HIFO" ? [...found].sort((a, b) => b.cost - a.cost) : found);
}

type Posting = {
  account: string;
  commodity: string;
  /** In hundredths. */
  units: number;
  /** The cost spec as written, or "" for none. */
  cost: string;
  price: number | null;
  /** Set when the price is written as a total, `@@`. */
  total?: number;
  /** The price is written without its currency. */
  bare?: boolean;
  /** The posting is written without its commodity. */
  unnamed?: boolean;
  /** The currency of the lot's cost, and of the price unless `priceCurrency` says otherwise; of plain cash, its commodity. */
  currency: Currency;
  priceCurrency?: Currency;
  /** Which number the journal leaves out for the balance to say. */
  leftOut?: "units" | "cost" | "price";
  /** What the posting weighs. */
  weight: number;
  /** Set when the units left out don't divide. */
  inexact?: boolean;
  /** The units as written, empty when left out. */
  text?: string;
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
  /** A run whose random stream loops writes fewer of these than it was asked for. */
  const distinct = new Set<string>();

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
      let own = chance(0.5) ? pick(METHODS) : null;
      if (account === "Assets:S2" && chance(0.15)) own = "NONE";
      const method = own ?? option ?? "STRICT";
      methods.set(account, method);
      count(`method ${method}`);
      const fromElsewhere = option ? "method from the option" : "method by default";
      count(own ? "method from the open directive" : fromElsewhere);
      text += `2026-01-01 open ${account}${own ? ` "${own}"` : ""}\n`;
    }
    text += "2026-01-01 open Assets:Cash\n2026-01-01 open Assets:New\n2026-01-01 open Assets:Mix\n2026-01-01 open Income:Gains\n\n";
    if (new Set([...methods.values()].map((m) => m === "NONE")).size > 1) count("a NONE account beside another");
    for (let k = 0, n = int(5); k < n; k++) text += `2026-01-0${1 + int(9)} price ${pick(COMMODITIES)} ${money(pick(PRICES))} ${pick(COST_CURRENCIES)}\n`;
    if (chance(0.5)) text += `2026-01-0${1 + int(9)} price USD ${pick(["0.90", "1.10"])} EUR\n`;
    text += "\n";

    const held: Held = new Map();
    /** Units held without a cost, by `account commodity`. */
    const loose = new Map<string, number>();
    /** The accounts which mostly have one commodity, so that a posting can leave it to them. */
    const single = new Map(accounts.filter(() => chance(0.4)).map((a) => [a, pick(COMMODITIES)]));
    /** The account a NONE sale emptied of a commodity: the next transaction writes a price there which names no currency. */
    let emptied: { account: string; commodity: string } | null = null;
    const transactions = 5 + int(11);
    // One journal in eight has a transaction that does not balance and no other fault, so that its rows can be compared.
    let unbalancedFrom = chance(0.12) ? 1 + int(transactions - 2) : null;
    const invalid = new Set<number>();
    if (unbalancedFrom === null && chance(0.22)) for (let k = 0, n = 1 + int(2); k < n; k++) invalid.add(1 + int(transactions - 1));
    // No units at a cost is reported and the transaction kept, so it too is the only fault of its journal.
    let zeroFrom = unbalancedFrom === null && invalid.size === 0 && chance(0.08) ? 1 + int(transactions - 2) : null;
    /** The `account commodity` of the lots bought and sold out in one transaction. */
    const cancelled = new Set<string>();
    let meantValid = true;
    let day = 2;
    /** What the next transaction sells from: the one before did not balance, or cancelled a lot there. */
    let followUp: { account: string; commodity: string; all?: boolean } | null = null;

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
      /** What the postings weigh by currency. */
      const weights = new Map<Currency, number>();
      /** The currencies with a number already left out: a second one could not be worked out. */
      const missing = new Set<Currency>();
      let failing: string | null = null;
      /** The currency of the lots `failing` could not take. */
      let failingCurrency: Currency | null = null;
      const made: string[] = [];
      let sold = null as { account: string; commodity: string } | null;
      let next = null as { account: string; commodity: string; all?: boolean } | null;
      let soldOut = null as { account: string; commodity: string } | null;
      let twoElided = false;
      /** The commodities `account` held before the transaction. */
      const holding = (account: string) =>
        new Set(
          [...[...before].flatMap(([k, lots]) => (lots.length > 0 ? [k] : [])), ...[...loose].flatMap(([k, n]) => (n !== 0 ? [k] : []))]
            .filter((k) => k.startsWith(`${account} `))
            .map((k) => k.slice(account.length + 1)),
        );

      const write = (p: Omit<Posting, "weight" | "text">, weight: number) => {
        const total = p.price !== null && p.leftOut !== "units" && chance(0.12) ? pick(TOTALS) : undefined;
        postings.push({ ...p, total, text: p.leftOut === "units" ? "" : written(p.units), weight });
        weights.set(p.currency, (weights.get(p.currency) ?? 0) + weight);
      };
      /** The last posting has no cost: where it is written with a total price, that is what it weighs. */
      const weighTotal = () => {
        const last = postings[postings.length - 1] as Posting;
        if (last.total === undefined) return;
        const weight = Math.sign(last.units) * last.total * 100;
        weights.set(last.currency, (weights.get(last.currency) as number) - last.weight + weight);
        last.weight = weight;
      };
      const somePrice = () => (chance(0.35) ? pick(PRICES) : null);
      /** A cent more or less for a number to work out to absorb, so that it doesn't divide; none beside a small weight. */
      const nudge = (units: number, cost: number) => (Math.abs(units * cost) > 10 * ONE && chance(0.35) ? pick([-ONE, ONE]) : 0);
      const canLeaveOut = (currency: Currency) => !missing.has(currency);
      /** Units held without a cost count too when the reference decides whether a posting reduces: these, with the transaction's own. */
      const plainUnits = (account: string, commodity: string) =>
        postings.reduce((n, p) => (p.account === account && p.commodity === commodity && p.cost === "" ? n + p.units : n), loose.get(`${account} ${commodity}`) ?? 0);

      /**
       * A posting that adds a lot of `sign` in `currency`, if nothing of the other sign would make it a reduction. With its units left
       * out it adds a lot whatever is held.
       */
      const addLot = (account: string, commodity: string, currency: Currency, sign: 1 | -1): boolean => {
        const key = `${account} ${commodity}`;
        const none = methods.get(account) === "NONE";
        const unitsLeftOut = t > 0 && chance(0.12) && canLeaveOut(currency);
        // Also a lot the transaction added in another currency, which a group booked earlier would make it reduce.
        const opposite = [...(view(currency).get(key) ?? []), ...(t > 0 ? (after.get(key) ?? []) : [])].some((l) => Math.sign(l.units) !== sign);
        const plain = plainUnits(account, commodity);
        if (!none && !unitsLeftOut && (opposite || (plain !== 0 && Math.sign(plain) !== sign))) return false;
        let units = sign * quantity();
        // Decimals that another amount of the commodity may be written with fewer of.
        if (unitsLeftOut && chance(0.3)) units = sign * pick(ODD_UNITS);
        if (unitsLeftOut && chance(0.1)) units = 0;
        let cost: number = pick(COSTS);
        let lotDate: Lot["date"] = date;
        let label: string | null = null;
        let price = somePrice();
        let spec: string;
        let leftOut: Posting["leftOut"];
        /** What the balance has beside the units times the cost, and the units the lot ends up with. */
        let extra = 0;
        let held = units;
        let weight: number | null = null;
        if (unitsLeftOut) {
          if (chance(0.3)) label = `l${int(4)}`;
          lotDate = chance(0.5) ? `2026-01-0${1 + int(day)}` : null;
          const dated = lotDate === null ? "" : `, ${lotDate}`;
          spec = `{${money(cost)} ${currency}${dated}${label === null ? "" : `, "${label}"`}}`;
          // A lot with the same cost, date and label would net against this one.
          if ((view(currency).get(key) ?? []).some((l) => lotKey(l) === lotKey({ units, cost, currency, date: lotDate, label }))) return false;
          price = null;
          leftOut = "units";
          made.push(sign > 0 ? "units left out, long" : "units left out, short");
          if (lotDate === null) made.push("units left out with no cost date");
          if (units === 0) made.push("units left out which work out to zero");
          else if ((cost === 3 * ONE || cost === 7 * ONE) && chance(0.5)) extra = nudge(units, cost);
          if (extra !== 0) {
            // What no sale can write stays behind as a crumb, which the model must know about.
            held = units + extra / cost;
            made.push("units left out which don't divide");
          }
        } else if (canLeaveOut(currency) && chance(0.09)) {
          // The cash is written, so the reference works the cost out. `{}` needs the price or the rest to name the currency.
          if (chance(0.5)) label = `w${t}-${postings.length}`;
          const quoted = label === null ? null : `"${label}"`;
          const bare = chance(0.5);
          if (bare) spec = `{${quoted ?? ""}}`;
          else spec = `{${currency}${quoted === null ? "" : `, ${quoted}`}}`;
          leftOut = "cost";
          made.push("cost number left out on a new lot", bare ? "purchase at {}" : "purchase at {CUR}");
          extra = nudge(units, cost);
          if (extra !== 0) {
            weight = units * cost + extra;
            cost = weight / units;
            extra = 0;
            made.push("cost left out which doesn't divide");
          }
        } else if (chance(0.1)) {
          const total = pick(TOTALS);
          spec = `{{${money(total)} ${currency}}}`;
          cost = (total * 100) / Math.abs(units);
          weight = sign * total * 100;
          made.push("total cost {{}}");
          if (!Number.isInteger(cost)) made.push("a total cost which doesn't divide");
        } else if (chance(0.1)) {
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
        write({ account, commodity, units, cost: spec, price, currency, leftOut, inexact: leftOut === "units" && extra !== 0 }, weight ?? units * cost + extra);
        add(after, key, { units: held, cost, currency, date: lotDate, label });
        made.push(sign > 0 ? "buy" : "short sale");
        return true;
      };

      /** A lot bought and sold out at once, where the account has none of the commodity for the sale to reduce instead. */
      const cancel = (account: string, commodity: string, currency: Currency): boolean => {
        const key = `${account} ${commodity}`;
        if (t > 0 && ((before.get(key) ?? []).length > 0 || (after.get(key) ?? []).length > 0 || plainUnits(account, commodity) !== 0)) return false;
        const units = quantity();
        const cost = pick(COSTS);
        const label = chance(0.3) ? `z${t}` : null;
        const spec = `{${money(cost)} ${currency}${label === null ? "" : `, "${label}"`}}`;
        for (const signed of chance(0.8) ? [units, -units] : [-units, units]) {
          write({ account, commodity, units: signed, cost: spec, price: null, currency }, signed * cost);
          add(after, key, { units: signed, cost, currency, date, label });
        }
        cancelled.add(key);
        next = { account, commodity };
        made.push("a lot bought and sold out in one transaction");
        return true;
      };

      /** The first lot the last posting `reduce` wrote took from. */
      let lastTaken: Lot | null = null;
      /**
       * A posting that reduces lots of `account commodity`: of everything (`all`) or some of it. With `wrong`, one that must not book.
       * `side` picks the sign of the lot it is aimed at; with `own`, the posting has that sign too, beside lots of the other one; with
       * `whole`, it asks for what one lot holds. Returns the currency and the sign of the lot aimed at.
       */
      const reduce = (
        account: string,
        commodity: string,
        all: boolean,
        wrong: boolean,
        side: number | null = null,
        own = false,
        whole = false,
      ): { currency: Currency; sign: number } | null => {
        const key = `${account} ${commodity}`;
        const method = methods.get(account) as Method;
        if (method === "NONE") return null;
        const targets = (before.get(key) ?? []).filter((l) => side === null || Math.sign(l.units) === side);
        if (targets.length === 0) return null;
        const target = pick(targets);
        const currency = target.currency;
        const sign = Math.sign(target.units);
        const inCurrency = (view(currency).get(key) ?? []).filter((l) => l.currency === currency);
        const same = inCurrency.filter((l) => Math.sign(l.units) === sign);
        if (same.length === 0 || (own && same.length === inCurrency.length)) return null;
        const lot = pick(same);
        const forms: Form[] = [{ kind: "currency", currency }, { kind: "empty" }, { kind: "empty" }];
        if (hasDate(lot)) forms.push({ kind: "date", date: lot.date });
        // A cost that doesn't divide cannot be written back.
        if (Number.isInteger(lot.cost)) {
          forms.push({ kind: "cost", cost: lot.cost, currency });
          if (chance(0.15)) forms.push({ kind: "number", cost: lot.cost });
        }
        if (lot.label !== null) forms.push({ kind: "label", label: lot.label });
        if (wrong) forms.push({ kind: "cost", cost: 9.99 * ONE, currency }, { kind: "label", label: "nope" }, { kind: "date", date: "2025-06-01" });
        nextForm: for (const form of shuffled(forms)) {
          const found = same.filter((l) => matches(l, form));
          const total = sum(found);
          const net = inCurrency.filter((l) => matches(l, form)).reduce((n, l) => n + l.units, 0);
          for (let attempt = 0; attempt < 4; attempt++) {
            let need: number;
            if (wrong) need = chance(0.4) ? total + pick([1, 100, 200]) : 1 + int(Math.max(1, total));
            else if (total === 0) break;
            // STRICT takes lots of both signs when the posting asks for what they come to together.
            else if (!own && attempt === 0 && bothSigns(inCurrency) && chance(0.3)) need = sign * net;
            else if (all) need = total;
            else if (whole && attempt === 0) need = Math.abs(lot.units);
            else if (chance(0.15)) need = total - pick([1, 1, 2, 10]);
            else if (chance(0.2)) need = Math.abs(pick(found).units);
            else need = total >= 100 && chance(0.8) ? 100 * (1 + int(Math.floor(total / 100))) : 1 + int(total);
            need = Math.floor(need);
            if (need <= 0) continue;
            const units = (own ? sign : -sign) * need;
            const booked = book(inCurrency, units, form, method);
            if ("error" in booked !== wrong) continue;
            // The reference crashes instead of reporting a booking error, leaving nothing to compare.
            if ("error" in booked && booked.error === "undated lot ordering") continue nextForm;
            const price = somePrice();
            const spec = {
              empty: "{}",
              cost: form.kind === "cost" ? `{${money(form.cost)} ${form.currency}}` : "",
              number: form.kind === "number" ? `{${money(form.cost)}}` : "",
              currency: `{${currency}}`,
              date: form.kind === "date" ? `{${form.date}}` : "",
              label: form.kind === "label" ? `{"${form.label}"}` : "",
            }[form.kind];
            if ("error" in booked) {
              write({ account, commodity, units, cost: spec, price, currency }, units * lot.cost);
              failing = booked.error;
              failingCurrency = currency;
              return { currency, sign };
            }
            // Read before the lots are changed in place.
            const everything = need === sum(same);
            const close = !everything && sum(same) - need <= 10;
            const beside = same.length < inCurrency.length;
            const mixed = bothSigns(booked.taken.map((x) => x.lot));
            let weight = 0;
            const first = booked.taken[0];
            if (first) lastTaken = { ...first.lot };
            for (const taken of booked.taken) {
              const change = { ...taken.lot, units: taken.delta };
              weight += change.units * change.cost;
              add(view(currency), key, { ...change });
              add(after, key, change);
            }
            write({ account, commodity, units, cost: spec, price, currency }, weight);
            made.push(
              { empty: "cost {}", cost: "cost {COST CUR}", number: "cost {COST}", currency: "cost {CUR}", date: "cost {DATE}", label: 'cost {"label"}' }[form.kind],
            );
            if (beside) made.push(own ? "lots of both signs: a posting adds to one side" : "lots of both signs: a posting reduces one side");
            if (mixed) made.push("lots of both signs: one posting takes both");
            if (booked.taken.some(({ lot }) => lot.date === null)) made.push("a reduction of an undated lot");
            if (cancelled.has(key)) made.push("a sale after a lot was cancelled");
            if (own) return { currency, sign };
            const name = sign > 0 ? "sale" : "buy-back";
            if (booked.taken.length > 1) made.push(`${name} over several lots`);
            else if (booked.taken[0]?.lot.units !== 0) made.push(`${name} of part of a lot`);
            if (everything) made.push(`${name} of everything`);
            if (close) made.push(`${name} of close to everything`);
            if (currencies(before.get(key) ?? []).size > 1 && !/EUR|USD/.test(spec)) made.push("no cost currency over lots in two");
            sold = { account, commodity };
            return { currency, sign };
          }
        }
        return null;
      };

      /**
       * With lots of both signs, two postings: one that adds to a side by naming its lot (only STRICT takes it) and one that reduces the
       * other, or one that reduces each side.
       */
      const twoSides = (account: string, commodity: string): boolean => {
        if (!bothSigns(before.get(`${account} ${commodity}`) ?? [])) return false;
        const side = pick([1, -1]);
        const own = methods.get(account)?.startsWith("STRICT") === true && chance(0.7);
        const first = reduce(account, commodity, false, false, side, own);
        const second = reduce(account, commodity, chance(0.2), false, -side);
        if (first && second) made.push(own ? "both signs: adds to one side, reduces the other" : "both signs: reduces each side");
        return first !== null || second !== null;
      };

      /**
       * A sale from a lot, and a purchase into the same lot, written before it or after it: the lot keeps its place when the purchase
       * is first, and comes back last when the sale took all of it and is first. The next transaction sells everything.
       */
      const topUp = (account: string, commodity: string): boolean => {
        const key = `${account} ${commodity}`;
        const lots = before.get(key) ?? [];
        if (lots.length === 0 || bothSigns(lots) || plainUnits(account, commodity) !== 0) return false;
        const order = (after.get(key) ?? []).map(lotKey);
        const at = postings.length;
        lastTaken = null;
        const out = reduce(account, commodity, false, false, null, false, chance(0.5));
        const lot = lastTaken as Lot | null;
        if (!out || !lot) return out !== null;
        // A top-up with written units would add a dated lot instead.
        if (!hasDate(lot)) return true;
        if (!Number.isInteger(lot.cost) || (after.get(key) ?? []).some((l) => Math.sign(l.units) !== out.sign)) return true;
        const units = out.sign * quantity();
        const spec = `{${money(lot.cost)} ${lot.currency}, ${lot.date}${lot.label === null ? "" : `, "${lot.label}"`}}`;
        write({ account, commodity, units, cost: spec, price: null, currency: lot.currency }, units * lot.cost);
        const purchaseFirst = chance(0.6);
        if (purchaseFirst) postings.splice(at, 0, postings.pop() as Posting);
        const soldOut = !(after.get(key) ?? []).some((l) => lotKey(l) === lotKey(lot));
        add(after, key, { ...lot, units });
        const now = after.get(key) ?? [];
        const to = now.findIndex((l) => lotKey(l) === lotKey(lot));
        if (purchaseFirst && to >= 0) {
          const kept = new Set(now.map(lotKey));
          const place = order.slice(0, order.indexOf(lotKey(lot))).filter((k) => kept.has(k)).length;
          now.splice(place, 0, ...now.splice(to, 1));
        }
        next = { account, commodity, all: true };
        const written = purchaseFirst ? "purchase" : "sale";
        made.push("a lot bought into and sold from in one transaction", `bought into and sold from, ${written} first`);
        if (soldOut) made.push(`bought into and sold from, ${written} first, the sale taking all the lot held`);
        return true;
      };

      /**
       * A posting that fails in a currency group of its own making: a negative cost, two costs to work out, neither units nor a cost, or a
       * cost whose currency nothing says.
       */
      const broken = (currency: Currency) => {
        const posting = (units: number, cost: string, leftOut: Posting["leftOut"], weight: number) =>
          write({ account: accounts[0] as string, commodity: "DDD", units, cost, price: null, currency, leftOut }, weight);
        const kind = pick(["a negative cost", "two costs to work out", "neither units nor a cost", "a cost in no currency"] as const);
        if (kind === "a negative cost") posting(500, `{${currency}}`, "cost", -500 * ONE - Math.abs(weights.get(currency) ?? 0));
        else if (kind === "two costs to work out") {
          posting(500, `{${currency}}`, "cost", 500 * ONE);
          posting(100, `{${currency}}`, "cost", 0);
        } else if (kind === "neither units nor a cost") posting(100, `{${currency}}`, "units", 0);
        else posting(100, "{}", undefined, 100 * ONE);
        missing.add(currency);
        return kind;
      };

      /**
       * All the lots of a commodity under NONE, each named in full: it is then no longer held. The next transaction writes a price
       * which names no currency.
       */
      const sellOutNone = (account: string, commodity: string): boolean => {
        const key = `${account} ${commodity}`;
        const lots = before.get(key) ?? [];
        // An undated lot cannot be cancelled by a posting with written units under NONE.
        if (lots.length === 0 || !lots.every(hasDate) || lots.some((l) => !Number.isInteger(l.cost) || !Number.isInteger(l.units))) return false;
        for (const l of lots) {
          const spec = `{${money(l.cost)} ${l.currency}, ${l.date}${l.label === null ? "" : `, "${l.label}"`}}`;
          write({ account, commodity, units: -l.units, cost: spec, price: null, currency: l.currency }, -l.units * l.cost);
          add(after, key, { ...l, units: -l.units });
        }
        soldOut = { account, commodity };
        made.push("a lot sold in full under NONE");
        return true;
      };

      /**
       * A price which names no currency, beside plain cash in another, so that only the account's lots can say it. With none, the
       * posting cannot be categorised.
       */
      const barePrice = (account: string, commodity: string) => {
        const lots = currencies([...before].flatMap(([k, l]) => (k.startsWith(`${account} `) ? l : [])));
        // With no lot left it is an error, which most journals do without.
        if (lots.size > 1 || (lots.size === 0 && !chance(0.35))) return;
        const currency = [...lots][0] ?? pick(COST_CURRENCIES);
        const units = quantity();
        const price = pick(PRICES);
        write({ account, commodity, units, cost: "", price, currency }, units * price);
        const last = postings[postings.length - 1] as Posting;
        last.total = undefined;
        last.bare = true;
        for (const sign of [1, -1])
          postings.push({ account: "Assets:Cash", commodity: "GBP", units: sign * 700, text: sign > 0 ? "7" : "-7", cost: "", price: null, currency: "GBP", weight: 0 });
        if (lots.size === 0) failing = "a price which nothing gives a currency, after a NONE sale in full";
        else made.push("a price without its currency after a NONE sale in full");
      };

      /** Units of the one commodity an account holds, at a price and with no cost: written, or left out for the price to say. */
      const pricedUnits = (account: string) => {
        const [commodity, ...others] = holding(account);
        if (commodity === undefined || others.length > 0) return;
        const currency = pick(COST_CURRENCIES);
        const units = quantity();
        const price = pick(PRICES);
        const leftOut = canLeaveOut(currency) && chance(0.5) ? "units" : undefined;
        if (leftOut) missing.add(currency);
        write({ account, commodity, units, cost: "", price, currency, leftOut }, units * price);
        weighTotal();
      };

      /** A posting which names no commodity where the account doesn't hold exactly one. */
      const noCommodity = () => {
        // `Assets:New` holds nothing before any transaction.
        const withCash = accounts.find((a) => holding(a).has("GBP"));
        let account = withCash !== undefined && chance(0.6) ? withCash : pick(accounts);
        if (chance(0.3)) account = "Assets:New";
        // `Assets:Mix` holds a lot and cash from the start, and only this touches it.
        else if (chance(0.2)) account = "Assets:Mix";
        const found = holding(account);
        if (found.size === 1) return;
        const sale = () => write({ account, commodity: "AAA", units: -100, cost: "{}", price: null, currency: "EUR" }, -100 * ONE);
        let why: string;
        if (found.size === 0) {
          if (chance(0.5)) write({ account, commodity: "GBP", units: 500, cost: "", price: null, currency: "GBP" }, 500 * ONE);
          write({ account, commodity: "AAA", units: 500, cost: "{2.00 EUR}", price: null, currency: "EUR" }, 1000 * ONE);
          sale();
          why = "bought in the same transaction";
        } else {
          if (!postings.some((p) => p.account === account && p.cost !== "" && p.commodity !== "DDD")) sale();
          why = [...found].filter((c) => c in HOME).length > 1 ? "two commodities held" : "cash held beside lots";
        }
        const p = postings.findLast((q) => q.account === account && q.cost !== "" && q.commodity !== "DDD") as Posting;
        p.unnamed = true;
        failing = `a commodity nothing gives: ${why}`;
        twoElided = chance(0.5);
        // Neither units nor commodity.
        if (chance(0.5)) p.text = "";
        // A second one in the other currency group, naming its currency or leaving it to the group, at any place.
        const other = p.currency === "EUR" ? "USD" : "EUR";
        if (chance(0.5) && canLeaveOut(other)) {
          const form = pick([`{2.00 ${other}}`, "{2.00}", "price"]);
          const price = form === "price" ? 2 * ONE : null;
          write({ account, commodity: "AAA", units: 100, cost: price === null ? form : "", price, currency: other }, 200 * ONE);
          const second = postings.pop() as Posting;
          second.unnamed = true;
          second.total = undefined;
          postings.splice(int(postings.length + 1), 0, second);
          made.push("two postings lack a commodity, in two groups");
        }
      };

      const fault = invalid.has(t)
        ? pick(["lots", "lots", "lots", "lots", "two failures", "two failures", "price currency", "no cost currency", "broken", "no commodity", "no commodity", "no commodity"] as const)
        : null;
      const wrong = fault === "lots" || fault === "two failures";
      if (t === 0) {
        write({ account: "Assets:Mix", commodity: "AAA", units: 500, cost: "{2.00 EUR}", price: null, currency: "EUR" }, 1000 * ONE);
        add(after, "Assets:Mix AAA", { units: 500, cost: 2 * ONE, currency: "EUR", date, label: null });
        write({ account: "Assets:Mix", commodity: "GBP", units: 500, cost: "", price: null, currency: "GBP" }, 500 * ONE);
        for (const account of accounts)
          for (const commodity of single.has(account) ? [single.get(account) as (typeof COMMODITIES)[number]] : shuffled(COMMODITIES).slice(0, 2 + int(2))) {
            const home = HOME[commodity] as Currency | null;
            const short = chance(0.12);
            // Both signs in one currency, to be matched against each other later.
            const both = chance(0.2) ? (home ?? pick(COST_CURRENCIES)) : null;
            for (let k = 0, n = 2 + int(3); k < n; k++) {
              const currency = both ?? (home === null || chance(0.08) ? pick(COST_CURRENCIES) : home);
              let sign: 1 | -1 = short ? -1 : 1;
              if (both !== null) sign = k === 0 || (k > 1 && chance(0.5)) ? 1 : -1;
              addLot(account, commodity, currency, sign);
            }
            if (both !== null) made.push("lots of both signs bought at the start");
          }
        const account = pick(accounts);
        if (chance(0.15)) cancel(account, single.get(account) ?? pick(COMMODITIES), pick(COST_CURRENCIES));
        for (const beside of accounts.filter((a) => !single.has(a) && chance(0.2))) {
          write({ account: beside, commodity: "GBP", units: 500, cost: "", price: null, currency: "GBP" }, 500 * ONE);
          made.push("plain cash held beside lots");
        }
      } else {
        if (emptied && zeroFrom !== t && !wrong) barePrice(emptied.account, emptied.commodity);
        emptied = null;
        if (chance(0.25)) pricedUnits(pick(accounts));
        if (followUp) reduce(followUp.account, followUp.commodity, followUp.all === true || chance(0.3), false);
        followUp = null;
        const actions = 1 + int(3);
        for (let tries = 0, done = 0; done < actions && tries < 20; tries++) {
          const account = pick(accounts);
          const own = single.get(account);
          const commodity = own !== undefined && chance(0.95) ? own : pick(COMMODITIES);
          const key = `${account} ${commodity}`;
          const home = HOME[commodity] as Currency | null;
          const currency = home === null || chance(0.08) ? pick(COST_CURRENCIES) : home;
          if (wrong && failing === null) {
            // Naming a lot of the posting's own sign is wrong under the ordered methods.
            if (reduce(account, commodity, false, true, null, chance(0.15))) done++;
            continue;
          }
          if (methods.get(account) === "NONE" && chance(0.3) && sellOutNone(account, commodity)) {
            done++;
            continue;
          }
          if (chance(0.12) && topUp(account, commodity)) {
            done++;
            continue;
          }
          if (chance(0.5) && twoSides(account, commodity)) {
            done++;
            continue;
          }
          const roll = r();
          if (roll < 0.18) done += addLot(account, commodity, currency, 1) ? 1 : 0;
          else if (roll < 0.28) done += addLot(account, commodity, currency, -1) ? 1 : 0;
          else if (roll < 0.33) done += cancel(account, commodity, currency) ? 1 : 0;
          else if (roll < 0.64) done += reduce(account, commodity, false, false) ? 1 : 0;
          else if (roll < 0.77) done += reduce(account, commodity, true, false) ? 1 : 0;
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
        // Units with a price whose number is left out, and no cost.
        const priced = pick(COST_CURRENCIES);
        if (canLeaveOut(priced) && chance(0.07)) {
          const units = -quantity();
          const price = pick(PRICES);
          missing.add(priced);
          write({ account: "Assets:Cash", commodity: "CHF", units, cost: "", price, currency: priced, leftOut: "price" }, units * price + nudge(units, price));
          made.push("price number left out");
        }
        // Foreign cash at a small rate or a total, now and then in an account that holds lots.
        if (chance(0.15)) {
          const units = pick([1, -1]) * pick([3000_00, 1234_00, 100_00, 7_00]);
          const price = pick([670_000, 123, 9_100_000]);
          const picked = pick(accounts);
          const account = chance(0.4) && !single.has(picked) ? picked : "Assets:Cash";
          const currency = pick(COST_CURRENCIES);
          write({ account, commodity: "JPY", units, cost: "", price, currency }, units * price);
          weighTotal();
          made.push("foreign cash at a small rate or a total");
        }
        // Plain units written with their own places, which round units left out of the same commodity.
        const leftOut = postings.find((p) => p.leftOut === "units");
        if (leftOut && chance(0.5)) {
          const units = pick([250, 200, 150, 100]);
          // Mostly with the places the left out units need, else they are rounded and seldom balance.
          const enough = chance(0.7) ? fewestPlaces(leftOut.units) : 0;
          const fewest = Math.max(1, fewestPlaces(units), enough);
          const text = (units / 100).toFixed(fewest + int(3 - fewest));
          for (const sign of [1, -1])
            postings.push({ ...leftOut, account: "Assets:Cash", units: sign * units, text: sign > 0 ? text : `-${text}`, cost: "", price: null, leftOut: undefined, weight: 0 });
          made.push("units left out beside plain units with other places");
        }
        // Plain cash in a third currency.
        if (chance(0.1)) {
          const units = pick([1, -1]) * quantity();
          write({ account: "Assets:Cash", commodity: "GBP", units, cost: "", price: null, currency: "GBP" }, units * ONE);
          made.push("plain cash in a third currency");
        }
        if (t === zeroFrom && chance(0.35) && canLeaveOut("EUR")) {
          // Reported as the file is read, and the posting is booked without the price: the cash it was to balance is left over.
          const total = pick(TOTALS) * (chance(0.5) ? -1 : 1);
          const account = pick([...accounts, "Assets:Cash"]);
          postings.push({ account, commodity: pick(COMMODITIES), units: 0, text: "", cost: "", price: ONE, total, currency: "EUR", leftOut: "units", weight: Math.abs(total) * 100 });
          weights.set("EUR", (weights.get("EUR") ?? 0) + Math.abs(total) * 100);
          missing.add("EUR");
          failing = total < 0 ? "a negative total price on units left out" : "a total price on units left out";
        } else if (t === zeroFrom) {
          const lots = [...before].filter(([, l]) => l.length > 0);
          const mixed = lots.filter(([, l]) => bothSigns(l));
          if (lots.length > 0 && postings.length > 0) {
            const [key, found] = pick(mixed.length > 0 && chance(0.6) ? mixed : lots);
            const [account, commodity] = key.split(" ") as [string, string];
            const { cost, currency } = pick(found);
            write({ account, commodity, units: 0, cost: `{${money(chance(0.5) ? cost : pick(COSTS))} ${currency}}`, price: null, currency }, 0);
            failing = "no units at a cost";
            // The error of another group drops the transaction.
            const other = currency === "EUR" ? "USD" : "EUR";
            if (chance(0.2) && canLeaveOut(other)) failing = `no units at a cost beside ${broken(other)}`;
          } else zeroFrom = t + 1;
        }
        if (fault === "no commodity") noCommodity();
        if (fault === "two failures" && failingCurrency !== null) {
          const free = COST_CURRENCIES.filter((c) => c !== failingCurrency && canLeaveOut(c));
          if (free.length > 0) made.push(`two currency groups fail: lots and ${broken(pick(free))}`);
        }
        if (fault === "broken") {
          const other = pick(COST_CURRENCIES);
          if (canLeaveOut(other)) failing = broken(other);
        }
      }
      if (postings.length === 0) continue;
      // Those that don't divide need more places than anything written.
      const rounded = postings.some(
        (p) =>
          p.leftOut === "units" &&
          postings.some((q) => q.commodity === p.commodity && places(q.text) > 0 && (p.inexact || places(q.text) < fewestPlaces(p.units))),
      );
      if (rounded) made.push("units left out which the written places round");

      let unbalanced = unbalancedFrom !== null && t >= unbalancedFrom && sold !== null && missing.size === 0 && failing === null;
      // A number that is left out is worked out from the cash, so the cash is written.
      const style = missing.size > 0 || unbalanced ? "written" : pick(["written", "written", "elided", "gain"] as const);

      // Not over an earlier failure, which drops the transaction: this one alone keeps it.
      if (fault === "price currency" && failing === null) {
        const priced = postings.filter((p) => /EUR|USD/.test(p.cost) && !p.leftOut);
        if (priced.length > 0) {
          const p = pick(priced);
          p.price = pick(PRICES);
          p.total = undefined;
          p.priceCurrency = p.currency === "EUR" ? "USD" : "EUR";
          failing = "price in another currency";
        }
      }
      // A cost that names no currency takes it from the price or from the one cost currency the account holds; one such posting alone
      // may also take the one currency the written amounts are in, which goes before the account's. Else the reference cannot tell what
      // the posting is. Plain units of a commodity are amounts in one more currency.
      const plain = postings.some((q) => q.cost === "" && q.price === null && q.leftOut === undefined);
      const unknown = postings.filter((p) => {
        if (p.cost === "" || p.price !== null || /EUR|USD/.test(p.cost) || p.commodity === "DDD") return false;
        const inAccount = new Set([...before].flatMap(([k, lots]) => (k.startsWith(`${p.account} `) ? lots.map((l) => l.currency) : [])));
        const others = new Set(postings.filter((q) => q !== p && (/EUR|USD/.test(q.cost) || q.commodity === "GBP")).map((q) => q.currency));
        return inAccount.size !== 1 || (others.size === 1 && !others.has(p.currency));
      });
      if (unknown.length > 1 || (unknown.length === 1 && (style === "elided" || weights.size !== 1 || plain))) {
        if (fault === "no cost currency") failing = "no currency to infer";
        else for (const p of unknown) p.price = pick(PRICES);
      }
      // A price may leave its currency to the one the account's lots cost, or to the rest of the transaction. Beside a cost it is
      // refused (`inferred-price`).
      for (const p of postings) {
        if (p.price === null || p.priceCurrency || p.cost !== "" || !chance(0.4)) continue;
        const inAccount = currencies([...before].flatMap(([k, lots]) => (k.startsWith(`${p.account} `) ? lots : [])));
        const fromLots = inAccount.size === 1 && inAccount.has(p.currency);
        // Not beside another posting which needs the rest to say its currency.
        const named = postings.every((q) => q.cost === "" || /EUR|USD/.test(q.cost));
        const fromRest = inAccount.size !== 1 && weights.size === 1 && named && !plain && style === "written" && !p.leftOut;
        if (!fromLots && !fromRest) continue;
        p.bare = true;
        made.push("a price without its currency", fromLots ? "a price without its currency, from the account's lots" : "a price without its currency, from the rest");
      }
      /** What the prices say the postings bring, by currency. */
      const proceeds = new Map<Currency, number>();
      for (const p of postings) {
        let brings = p.weight;
        if (p.total !== undefined) brings = Math.sign(p.units) * p.total * 100;
        else if (p.price !== null) brings = p.units * p.price;
        proceeds.set(p.currency, (proceeds.get(p.currency) ?? 0) + brings);
      }

      // Where the account held one commodity before the transaction, a posting with a cost or a price may leave it out.
      for (const p of postings) {
        if (!accounts.includes(p.account) || (p.cost === "" && p.price === null) || (p.leftOut === "units" && p.total !== undefined)) continue;
        const found = holding(p.account);
        if (found.size !== 1 || !found.has(p.commodity) || !chance(0.5)) continue;
        p.unnamed = true;
        const units = p.leftOut === "units" ? "no units" : "units";
        made.push("a commodity left to the account", `left to the account: ${units} and a ${p.cost === "" ? "price" : "cost"}`);
        if (p.units === 0 && p.leftOut === undefined) made.push("left to the account: zero units");
      }

      const lines = postings.map((p) => {
        const units = p.text ? `${p.text} ` : "";
        const at = p.bare ? "" : ` ${p.priceCurrency ?? p.currency}`;
        let price = "";
        if (p.total !== undefined) price = ` @@ ${money(p.total)}${at}`;
        else if (p.price !== null) price = ` @ ${money(p.price)}${at}`;
        if (p.leftOut === "price") price = ` @${at}`;
        return `  ${p.account}  ${units}${p.unnamed ? "" : p.commodity}${p.cost === "" ? "" : ` ${p.cost}`}${price}\n`;
      });
      /** Puts a posting of the cash or the gain at any place among the others, and says where. */
      const insert = (line: string): "first" | "between" | "last" => {
        const at = chance(0.5) ? lines.length : int(lines.length + 1);
        let where: "first" | "between" | "last" = at === 0 ? "first" : "between";
        if (at === lines.length) where = "last";
        lines.splice(at, 0, line);
        return where;
      };
      /** The currency groups with a number left out. */
      const open = new Set(missing);
      if (style === "elided") made.push(`cash left out, written ${insert("  Assets:Cash\n")}`);
      else if (style === "written") {
        let off = unbalanced ? pick([-5, -2, -1, 1, 3]) * 100 * ONE : 0;
        // An amount may leave its currency to the rest of the transaction, when that has only one.
        const oneCurrency =
          weights.size === 1 &&
          !postings.some((p) => p.cost === "" && p.price === null) &&
          postings.every((p) => p.cost === "" || /EUR|USD/.test(p.cost) || (p.price !== null && !p.bare));
        const cash = (number: string, c: Currency) => {
          const bare = oneCurrency && chance(0.15);
          if (bare) made.push("an amount without a currency");
          insert(`  Assets:Cash  ${number}${bare ? "" : ` ${c}`}\n`);
        };
        let missedBy = 0;
        for (const [c, w] of weights) {
          // A second number left out in a group would be one too many, which only `broken` writes.
          const leftOut = !unbalanced && !open.has(c) && chance(c === "GBP" ? 0.5 : 0.08);
          if (leftOut) {
            open.add(c);
            made.push("cash written with its currency only");
            insert(`  Assets:Cash  ${c}\n`);
          } else if (!unbalanced && failing === null && !open.has(c) && c !== "GBP" && w % ONE === 0 && chance(0.12)) {
            // Two amounts, the coarser to the cent: the tolerance is 0.005, and they miss by about that. In thousandths.
            const miss = pick([-6, -5, -4, 4, 5, 6]);
            missedBy = Math.max(missedBy, Math.abs(miss));
            cash(amount(-w - 100 * ONE), c);
            cash(((1000 + miss) / 1000).toFixed(3), c);
            made.push("amounts which miss by about the tolerance", `amounts which miss by ${(Math.abs(miss) / 1000).toFixed(3)}`);
          } else cash(amount(off - w), c);
          off = 0;
        }
        if (missedBy > 5) unbalanced = true;
      } else {
        for (const [c, p] of proceeds) insert(`  Assets:Cash  ${amount(-p)} ${c}\n`);
        made.push(`gain left out, written ${insert("  Income:Gains\n")}`);
      }
      if (twoElided) {
        insert("  Assets:Cash\n");
        insert("  Income:Gains\n");
        made.push("a commodity nothing gives beside two elided postings");
      }
      text += `${date} * "t${t}"\n${lines.join("")}\n`;
      if (open.size > 1) made.push(`numbers left out in ${open.size} currency groups`);
      const openSales = postings.filter((p) => p.cost === "{}" && p.leftOut === undefined);
      const openBuys = postings.filter((p) => p.leftOut === "cost");
      if (openSales.length > 0 && openBuys.length > 0) {
        made.push("a purchase with its cost left out beside a sale at {}");
        if (openBuys.some((p) => openSales.some((s) => s.currency === p.currency))) made.push("the same, in one currency group");
      }

      // What is reported while the transaction is booked all the same.
      const kept = failing === "no units at a cost" || failing === "price in another currency" || (failing?.includes("total price on units left out") ?? false);
      if (failing !== null) {
        meantValid = false;
        count(`invalid: ${failing}`);
        if (style !== "written") count(`invalid: ${failing}, with the cash or the gain left out`);
        for (const shape of made) if (/^two |two elided postings$/.test(shape)) count(shape);
        if (!kept) continue;
        zeroFrom = null;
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
      followUp ??= next;
      emptied = soldOut;
      for (const p of postings) {
        if (p.cost !== "" || !(accounts.includes(p.account) || p.account === "Assets:Mix")) continue;
        const key = `${p.account} ${p.commodity}`;
        loose.set(key, (loose.get(key) ?? 0) + p.units);
      }
      for (const shape of made) count(shape);
      count({ written: "cash written", elided: "cash left out", gain: "gain left out" }[style]);
      if (postings.some((p) => p.price !== null)) count("with a price");
      if (postings.some((p) => p.total !== undefined && p.leftOut !== "price")) count("total price @@");
      const small = (x: number | null) => x !== null && x > 0 && x < ONE / 10;
      if (postings.some((p) => p.leftOut !== "price" && p.total === undefined && small(p.price))) count("a price below 0.1");
      if (postings.some((p) => /\{0\.0/.test(p.cost))) count("a cost below 0.1");
      if (postings.some((p) => p.units % 100 !== 0)) count("units with decimals");
      if (new Set(postings.map((p) => p.commodity)).size > 1) count("several commodities in a transaction");
      if (weights.size > 1) count("several currency groups in a transaction");
    }
    if (meantValid) meantValidJournals++;
    distinct.add(text);
    return { text, used: ["EUR", "USD", "GBP", "JPY", ...COMMODITIES, "CHF"], meantValid };
  }

  const summary = () =>
    `  booking journals: ${journals} (${distinct.size} distinct), ${meantValidJournals} meant to be valid; shapes as times (journals): ${[...shapes]
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([shape, s]) => `${shape} ${s.times} (${s.journals})`)
      .join(", ")}`;

  return { journal, summary };
}
