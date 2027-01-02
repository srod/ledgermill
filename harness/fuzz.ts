// bun harness/fuzz.ts [COUNT] [SEED] [--keep] [--save DIR] [--save-skipped]
// bun harness/fuzz.ts --graph [COUNT] [SEED] [--keep] [--save DIR] [--save-skipped]
// bun harness/fuzz.ts --beancount [COUNT] [SEED] [--keep] [--save DIR] [--save-skipped]
// bun harness/fuzz.ts --both-ways [COUNT] [SEED] [--keep] [--save DIR] [--save-skipped]
// bun harness/fuzz.ts --multi [COUNT] [SEED] [--keep] [--save DIR] [--save-skipped]
// bun harness/fuzz.ts --booking [COUNT] [SEED] [--keep] [--save DIR] [--save-skipped]
// bun harness/fuzz.ts --numbers [COUNT] [SEED] [--keep] [--save DIR] [--save-skipped]
// bun harness/fuzz.ts --lines [COUNT] [SEED] [--keep] [--save DIR] [--save-skipped]
// `--lines`: hledger journals about how lines are read (blank lines, indentation, comments, last lines), from line-forms.ts.
// `--numbers`: hledger journals that declare how numbers are written again and again, from number-declarations.ts.
// `--booking`: Beancount journals about lots and booking methods, from booking.ts; the summary counts the shapes written.
// Random journals, mostly valid, compared like the corpus: hledger against our wasm. Covers
// amount forms, decimal marks and digit groups, directives, prices, lots, elided amounts,
// inferred prices, conversion postings, virtual postings, balance assertions and assignments (small
// numbers, so that assertions often hold) and big numbers. Journals sometimes have `P` lines. Each
// journal is compared raw, formatted (`format()` must keep what hledger reads), under `--cost` and under one or two random `--value=DATE,COMM`.
// With `--graph`: dense random networks of prices (9 to 11 commodities, 1 to 16 `P` lines) valued
// by two random `--value` runs each, raw and `--cost` too. Each journal is also asked two `holdings()` questions
// (no end date, and one end date; a random valuation commodity). `--save DIR` writes the journals that fail
// there, with their questions. With `--beancount`: random Beancount journals (price directives among seven
// commodities, lots, price annotations, plain units of either sign) compared against bean-check and bean-query
// for their transactions and postings, their prices, their cost and, at several dates and commodities,
// their value and holdings; one in five has a digit other than 0-9, one in five has a margin comment (`!`, `&`, `?`, `%` or `:`) on the first line and three in ten on the last line, half of those without a final newline (a quarter of the files with a comment have CRLF line ends; the summary counts them), three in ten also use the one-letter currency X, which bean-check reads only before a space or a line end, so `{2 X}` is refused by both; one in four has `plugin "beancount.plugins.implicit_prices"` (now and then twice), one in four `plugin "beancount.plugins.auto_accounts"` (some or all `open` lines dropped, now and then) three in ten `plugin "beancount.plugins.noduplicates"` (now and then twice) and three in ten `plugin "beancount.plugins.sellgains"` (now and then twice), each at a random top-level position, three in ten `plugin "beancount.plugins.check_commodity"` (now and then twice; `commodity` directives for all, none or some of the currencies a journal uses, in a set each currency at most once), never with a configuration string; six journals in ten have lots bought and sold (or bought again) with a price next to the cost, the cash or the gain written so that the proceeds match, miss within the plugin's limit or miss beyond it (now and then a total price that does not divide or a negative price, never a price with no number, which crashes the reference); half of the journals also write one to three entries again (a transaction, a `price`, an `open` or the `balance`, and in a set now and then one of the previous file), and the summary counts them (`--both-ways` writes no plugin line). With `--both-ways`: Beancount journals of 3 or 4 commodities with up to 9 prices, several pairs
// priced in both directions at rates whose inverse is not exact (3, 7, 11, 0.3), a few one way, and plain holdings, compared
// the same way: the evidence for "a pair priced both ways" in spec/beancount/convert-rates.md. Every case must
// PASS or SKIP; any FAIL is printed with its journal and makes the exit code 1. The summary counts the SKIPs by what
// was refused; a SKIP for a refusal not in `EXPECTED_SKIPS` (lib.ts) is printed like a FAIL and fails the run too.
// `--save-skipped` makes `--save DIR` keep the journals with a SKIP as well, to rerun one with `real.ts`.
// With `--multi`: sets of 2 to 4 files (at least one Beancount, the rest Beancount or hledger, in a shuffled manifest order) made by
// the generators above, with the same account and commodity names and overlapping dates, so that days tie and holdings are added; their
// Beancount files get the same margin comments as with `--beancount`. Each
// set is compared as several ledgers (README, "Several ledgers"). A FAIL prints the files in manifest order; `--save DIR` writes them
// as `multi-SEED-N-I.beancount|journal` (I is the position in the manifest) with a `multi-SEED-N.txt` that names the questions.
// Then COUNT hledger include trees, alone or next to Beancount files (includes-fuzz.ts); `--save DIR` writes each as the
// directory `tree-SEED-N`, which `real.ts` takes. Last, one set per 5 of COUNT that holds both an hledger tree and a Beancount one
// (mixed-tree-fuzz.ts); a failing one is the directory `mixed-SEED-N`. Also 5 times COUNT trees of repeated includes
// (repeat-fuzz.ts), a failing one the directory `repeat-SEED-N`.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  beanFormatLine,
  type Comparison,
  compareAll,
  count as countVerdict,
  CRASHED,
  counts as newCounts,
  countsLine,
  EXPECTED_SKIPS,
  formatLine,
  type HoldingQuestion,
  type Query,
  skipReason,
  summarize,
  tallies,
  tally,
  unexpectedSkips,
} from "./lib.ts";
import { beanCaseFiles, compareBeanTree, type BeanTree } from "./bean-includes.ts";
import { fuzzBeanTrees } from "./bean-tree-fuzz.ts";
import { bookingFuzzer } from "./booking.ts";
import { saveCase } from "./include-tree.ts";
import { fuzzTrees } from "./includes-fuzz.ts";
import { fuzzMixedTrees } from "./mixed-tree-fuzz.ts";
import { knownDifferences } from "./booking-known.ts";
import { lineForms } from "./line-forms.ts";
import { numberDeclarations } from "./number-declarations.ts";
import { fuzzRepeats } from "./repeat-fuzz.ts";
import { rng } from "./rng.ts";

const saveAt = process.argv.indexOf("--save");
const saveDir = saveAt < 0 ? null : (process.argv[saveAt + 1] ?? null);
const args = process.argv.slice(2).filter((a, i, all) => !a.startsWith("--") && all[i - 1] !== "--save");
const count = Number(args[0] ?? 500);
const seed = Number(args[1] ?? 1);
const keep = process.argv.includes("--keep");
const saveSkipped = process.argv.includes("--save-skipped");
const modes = ["--numbers", "--lines", "--graph", "--beancount", "--booking", "--both-ways", "--multi"].filter((m) => process.argv.includes(m));
if (modes.length > 1) {
  console.error(`fuzz.ts runs one kind of journal at a time, not ${modes.join(" and ")}`);
  process.exit(2);
}
const graph = process.argv.includes("--graph");
const bothWays = process.argv.includes("--both-ways");
const booking = process.argv.includes("--booking");
const beancount = bothWays || booking || process.argv.includes("--beancount");
const multi = process.argv.includes("--multi");
const numbers = process.argv.includes("--numbers") ? numberDeclarations(seed) : null;
const lineJournals = process.argv.includes("--lines") ? lineForms(seed) : null;

const r = rng(seed);
// Its own stream: asking holdings questions must not change the journals a seed gives.
const rq = rng(seed ^ 0x5bd1e995);
const int = (n: number) => Math.floor(r() * n);
const pick = <T>(xs: readonly T[]): T => xs[int(xs.length)] as T;
const chance = (p: number) => r() < p;

// ───────────── numbers ─────────────
type N = { v: bigint; dp: number };
const places = [0, 0, 1, 2, 2, 3, 5] as const;
function randomN(dp: number = pick(places)): N {
  // Zeros with places matter: summing onto a zero keeps the other term's places.
  if (chance(0.08)) return { v: 0n, dp };
  const big = chance(0.03);
  const magnitude = big ? 10n ** BigInt(16 + int(15)) : 1n;
  const v = (BigInt(1 + int(chance(0.2) ? 100000 : 3000)) * magnitude) * (chance(0.5) ? 1n : -1n);
  return { v, dp };
}
const neg = (x: N): N => ({ v: -x.v, dp: x.dp });
const mul = (a: N, b: N): N => ({ v: a.v * b.v, dp: a.dp + b.dp });
const nudge = (x: N): N => (chance(0.2) ? { v: x.v + (chance(0.5) ? 1n : -1n), dp: x.dp } : x);

type Style = { mark: "." | ","; group: "" | "," | "." | " " };
function digits(x: N, style: Style): string {
  const negative = x.v < 0n;
  const abs = (negative ? -x.v : x.v).toString().padStart(x.dp + 1, "0");
  let int_ = abs.slice(0, abs.length - x.dp);
  const frac = abs.slice(abs.length - x.dp);
  if (style.group && int_.length > 3) {
    const parts: string[] = [];
    while (int_.length > 3) {
      parts.unshift(int_.slice(-3));
      int_ = int_.slice(0, -3);
    }
    parts.unshift(int_);
    int_ = parts.join(style.group);
  }
  return `${negative ? "-" : ""}${int_}${x.dp ? `${style.mark}${frac}` : ""}`;
}

// ───────────── amounts ─────────────
// `--multi` names the commodities it shares with Beancount by two letters: a one-letter currency in a Beancount cost (`{2 X}`) makes
// bean-check refuse the file, and with X and Y in most files most sets would carry a refused ledger (only `--beancount` writes X).
const [X, Y] = multi ? (["XX", "YY"] as const) : (["X", "Y"] as const);
const COMMODITIES = ["EUR", "USD", X, Y, "$", "AB", '"A B"'] as const;
function amount(c: string, x: N, style: Style): string {
  const n = digits(x, style);
  if (c === "$") return x.v < 0n ? `-$${digits(neg(x), style)}` : `$${n}`;
  if (c === "AB") return chance(0.5) ? `${n} AB` : `AB ${n}`;
  if (c === '"A B"') return `${n} "A B"`;
  return chance(0.15) ? `${n}${c}` : `${n} ${c}`;
}

// A file-wide style: a period mark with comma groups, or the reverse, or spaces. The file
// declares it with `decimal-mark` when ambiguous amounts like `1,000` could appear.
function fileStyle(): { style: Style; header: string } {
  switch (int(4)) {
    case 0:
      return { style: { mark: ".", group: "" }, header: "" };
    case 1:
      return { style: { mark: ".", group: "," }, header: "decimal-mark .\n" };
    case 2:
      return { style: { mark: ",", group: "." }, header: "decimal-mark ,\n" };
    default:
      return { style: { mark: ",", group: " " }, header: chance(0.5) ? "commodity 1 000,00 EUR\n" : "decimal-mark ,\n" };
  }
}

// ───────────── transactions ─────────────
const ACCOUNTS = ["a", "b", "c:d", "e", "f:g:h", "Assets:Bank Account"] as const;
const CONVERSION = ["equity:conversion", "equity:trading:x", "equity:trade"] as const;
const comment = () => (chance(0.15) ? `  ; c${int(9)}` : chance(0.04) ? "  ; date:2026-01-02" : "");
// With `--multi` the hledger accounts take the names of the Beancount generator's, so that the ledgers of a set share accounts.
const MULTI_ACCOUNTS: Record<string, string> = {
  a: "Assets:A",
  b: "Assets:B",
  c: "Assets:L2",
  "c:d": "Assets:C",
  e: "Assets:A:Sub",
  "f:g:h": "Assets:L1",
  "Assets:Bank Account": "Assets:L2:Sub",
  "a:b": "Assets:L2:Sub",
  "a:b:c": "Assets:C",
  "a:d": "Assets:A:Sub",
  ab: "Assets:L1",
  z: "Equity:O",
};
const accountOf = (account: string): string => (multi ? (MULTI_ACCOUNTS[account] ?? account) : account);
const line = (account: string, body: string) => `    ${accountOf(account)}${body ? `  ${body}` : ""}${comment()}\n`;

function transaction(style: Style): string {
  const status = pick(["", "* ", "! "]);
  const code = chance(0.1) ? `(${int(99)}) ` : "";
  let t = `2026-01-0${1 + int(3)} ${status}${code}t${int(9)}\n`;
  const c1 = pick(COMMODITIES);
  let c2 = pick(COMMODITIES);
  while (c2 === c1) c2 = pick(COMMODITIES);
  const acct = () => pick(ACCOUNTS);
  switch (int(11)) {
    case 0: {
      // one commodity, last amount elided or written (sometimes off by one: must fail in both)
      const dp = pick(places);
      let sum = 0n;
      for (let k = 0, n = 1 + int(3); k < n; k++) {
        const x = randomN(dp);
        sum += x.v;
        t += line(acct(), amount(c1, x, style));
      }
      t += line(acct(), chance(0.5) ? "" : amount(c1, nudge({ v: -sum, dp }), style));
      break;
    }
    case 1: {
      const q = randomN();
      const p = { ...randomN(), v: BigInt(1 + int(500)) };
      t += line("a", `${amount(c1, q, style)} @ ${amount(c2, p, style)}`);
      t += line("b", chance(0.3) ? "" : amount(c2, nudge(neg(mul(q, p))), style));
      break;
    }
    case 2: {
      const q = randomN();
      const total = { ...randomN(), v: BigInt(1 + int(5000)) * (chance(0.3) ? -1n : 1n) };
      t += line("a", `${amount(c1, q, style)} @@ ${amount(c2, total, style)}`);
      t += line("b", amount(c2, neg(q.v < 0n ? neg(total) : total), style));
      break;
    }
    case 3: {
      // price inference
      t += line("a", amount(c1, randomN(), style));
      if (chance(0.4)) t += line("e", amount(c1, randomN(), style));
      t += line("b", amount(c2, randomN(), style));
      if (chance(0.3)) t += line("c", amount(c2, randomN(), style));
      break;
    }
    case 4: {
      // a conversion pair after a priced posting
      const q = randomN();
      const p = { ...randomN(), v: BigInt(1 + int(50)) };
      const cost = mul(q, p);
      const total = chance(0.4);
      t += line("a", total ? `${amount(c1, q, style)} @@ ${amount(c2, cost.v < 0n ? neg(cost) : cost, style)}` : `${amount(c1, q, style)} @ ${amount(c2, p, style)}`);
      const pair = [line(pick(CONVERSION), amount(c1, neg(q), style)), line(pick(CONVERSION), amount(c2, cost, style))];
      if (chance(0.3)) pair.reverse();
      t += pair.join("");
      t += line("b", amount(c2, nudge(neg(cost)), style));
      break;
    }
    case 5: {
      // lots, with or without a price
      const q = randomN();
      const p = { ...randomN(), v: BigInt(1 + int(500)) };
      const lot = chance(0.5)
        ? `{${amount(c2, p, style)}}`
        : chance(0.5)
          ? `{{${amount(c2, mul(q.v < 0n ? neg(q) : q, p), style)}}}`
          : `{=${amount(c2, p, style)}} [2026-01-02] (l${int(3)})`;
      t += line("a", `${amount(c1, q, style)} ${lot}${chance(0.3) ? ` @ ${amount(c2, p, style)}` : ""}`);
      t += line("b", chance(0.5) ? "" : amount(c1, neg(q), style));
      break;
    }
    case 6: {
      // several amounts, some priced alike, into one elided posting: what the elided amount's
      // places come out as depends on how equal-looking terms are grouped and summed
      const unit = { v: BigInt(1 + int(3)) * 5n, dp: 1 };
      const total = { v: BigInt(1 + int(3)) * 50n, dp: 2 };
      for (let k = 0, n = 2 + int(4); k < n; k++) {
        const x = chance(0.3) ? { v: 0n, dp: pick(places) } : randomN();
        const form = int(4);
        if (form === 0) t += line(acct(), amount(c1, x, style));
        else if (form === 1) t += line(acct(), amount(c2, x, style));
        else if (form === 2) t += line(acct(), `${amount(c1, x, style)} @ ${amount(c2, unit, style)}`);
        else t += line(acct(), `${amount(c1, x, style)} @@ ${amount(c2, total, style)}`);
      }
      t += line("c", "");
      break;
    }
    case 7: {
      // virtual postings
      t += line("a", amount(c1, randomN(), style));
      t += line("(v)", chance(0.5) ? amount(c2, randomN(), style) : "");
      t += line("[bv]", amount(c1, randomN(0), style));
      t += line("[bw]", chance(0.5) ? "" : amount(c1, randomN(0), style));
      t += line("b", "");
      break;
    }
    case 8: {
      // exponents and odd number forms
      const x = randomN(0);
      const form = pick([`${x.v}e0`, `${x.v}0e-1`, `+${x.v < 0n ? -x.v : x.v}`, `${x.v}.`]);
      t += line("a", `${form} ${c1}`);
      t += line("b", "");
      break;
    }
    case 9: {
      // conversion postings anywhere around one or two priced postings, with numbers equal or
      // close to their quantities and costs, then balanced by cost or by quantity at random
      const sums = [new Map<string, N>(), new Map<string, N>()];
      const add = (c: string, x: N, only?: number) => {
        sums.forEach((m, i) => {
          if (only !== undefined && only !== i) return;
          const s = m.get(c) ?? { v: 0n, dp: 0 };
          const dp = Math.max(s.dp, x.dp);
          m.set(c, { v: s.v * 10n ** BigInt(dp - s.dp) + x.v * 10n ** BigInt(dp - x.dp), dp });
        });
      };
      const near = (x: N): N => (chance(0.6) ? x : { v: x.v * 10n + BigInt(int(11) - 5), dp: x.dp + 1 });
      const lines: string[] = [];
      const priced: { q: N; cost: N }[] = [];
      for (let k = 0, n = 1 + int(2); k < n; k++) {
        const q = priced[0] && chance(0.3) ? priced[0].q : randomN(pick([0, 1, 2]));
        const unit = { v: BigInt(1 + int(9)), dp: pick([0, 0, 1]) };
        const cost = mul(q, unit);
        priced.push({ q, cost });
        lines.push(line(`a${k}`, `${amount(c1, q, style)} @ ${amount(c2, unit, style)}`));
        add(c2, cost, 0);
        add(c1, q, 1);
      }
      for (let k = 0, n = 1 + int(4); k < n; k++) {
        const p = pick(priced);
        const form = int(3);
        const c = form === 0 ? c1 : form === 1 ? c2 : pick([c1, c2]);
        const x = form === 0 ? near(neg(p.q)) : form === 1 ? near(p.cost) : randomN(0);
        lines.push(line(pick(CONVERSION), amount(c, x, style)));
        add(c, x);
      }
      for (let k = 0, n = int(3); k < n; k++) {
        const c = pick(COMMODITIES);
        const x = chance(0.5) ? near(pick(priced).q) : randomN(0);
        lines.push(line(acct(), amount(c, x, style)));
        add(c, x);
      }
      for (let k = lines.length - 1; k > 0; k--) {
        const j = int(k + 1);
        [lines[k], lines[j]] = [lines[j] as string, lines[k] as string];
      }
      for (const [c, s] of sums[int(2)] as Map<string, N>) if (s.v !== 0n) lines.push(line("b", amount(c, neg(s), style)));
      t += lines.join("");
      break;
    }
    default: {
      // transactions made only of conversion accounts
      const dp = pick(places);
      let sum = 0n;
      for (let k = 0, n = 2 + int(3); k < n; k++) {
        const x = randomN(dp);
        sum += x.v;
        t += line(pick(CONVERSION), amount(c1, x, style));
      }
      t += line(pick(CONVERSION), chance(0.5) ? "" : amount(c1, { v: -sum, dp }, style));
    }
  }
  return t;
}

// ───────────── balance assertions and assignments ─────────────
const BALANCE_ACCOUNTS = ["a", "a:b", "a:b:c", "a:d", "ab", "c"] as const;
const BALANCE_COMMODITIES = ["EUR", "USD", X, ""] as const;
const PLAIN: Style = { mark: ".", group: "" };
/** A small number, now and then with places, so that sums and assertions meet. */
function small(): N {
  const dp = pick([0, 0, 0, 1, 2]);
  return { v: BigInt(int(9) - 4) * 10n ** BigInt(dp), dp };
}
const withCommodity = (c: string, x: N) => (c === "" ? digits(x, PLAIN) : `${digits(x, PLAIN)} ${c}`);
const assertion = () => `${pick(["=", "==", "=*", "==*"])}${chance(0.5) ? " " : ""}${withCommodity(pick(BALANCE_COMMODITIES), small())}`;

function balanceTransaction(): string {
  let t = `2026-01-0${1 + int(5)} t${int(9)}\n`;
  const dated = () => (chance(0.1) ? `  ; date:2026-01-0${1 + int(5)}` : "");
  const name = (account: string) => (chance(0.1) ? `(${accountOf(account)})` : accountOf(account));
  const plain = (account: string, body: string) => `    ${name(account)}  ${body}${dated()}\n`;
  const account = () => pick(BALANCE_ACCOUNTS);
  const c = pick(BALANCE_COMMODITIES);
  switch (int(5)) {
    case 0: {
      // plain postings, some with an assertion; the last one balances (or is elided)
      let sum = 0n;
      const dp = pick([0, 0, 1, 2]);
      for (let k = 0, n = 1 + int(3); k < n; k++) {
        const x = { v: BigInt(int(9) - 4) * 10n ** BigInt(dp), dp };
        sum += x.v;
        t += plain(account(), `${withCommodity(c, x)}${chance(0.4) ? ` ${assertion()}` : ""}`);
      }
      t += plain(account(), chance(0.5) ? "" : `${withCommodity(c, { v: -sum, dp })}${chance(0.3) ? ` ${assertion()}` : ""}`);
      break;
    }
    case 1: {
      // assignments, the partner takes what is left
      for (let k = 0, n = 1 + int(2); k < n; k++) t += plain(account(), assertion());
      t += plain("z", "");
      break;
    }
    case 2: {
      // a plain posting, an assignment of the same or another account, an elided partner
      t += plain(account(), `${withCommodity(c, small())}${chance(0.4) ? ` ${assertion()}` : ""}`);
      t += plain(account(), assertion());
      t += plain("z", "");
      break;
    }
    case 3: {
      // lots and prices on the postings, then an assignment that zeroes them
      const lot = pick(["{10 EUR}", "{{30 EUR}}", "[2026-01-01] (l) {10 EUR}", "@ 3 EUR", "@@ 9 USD"]);
      t += plain(account(), `${withCommodity(X, small())} ${lot}`);
      if (chance(0.5)) t += plain(account(), withCommodity(X, small()));
      t += plain(account(), assertion());
      t += plain("z", "");
      break;
    }
    default: {
      // an assertion on the elided posting's account, before or after it, with an assignment
      t += plain("e", "");
      t += plain(account(), assertion());
      t += plain("e", `${withCommodity(c, { v: 0n, dp: 0 })} ${assertion()}`);
      break;
    }
  }
  return t;
}

function balanceJournal(): { text: string; second?: string } {
  let text = chance(0.3) ? `${priceLines(1 + int(3), ["EUR", "USD", X], PLAIN)}\n` : "";
  for (let k = 0, n = 1 + int(5); k < n; k++) text += `${balanceTransaction()}\n`;
  const second = chance(0.2) ? `${balanceTransaction()}\n` : undefined;
  return second === undefined ? { text } : { text, second };
}

// ───────────── rules ─────────────
// Automated (`=`) and periodic (`~`) rules are read and ignored, so a journal with them gives the
// transactions it gives without them. Their postings are read like any posting, and in a rule `*`
// may stand before an amount.
const QUERIES = ["expenses", "acct:a", "desc:foo", "re:[", "date:garbage", "amt:>10", ""] as const;
const PERIODS = ["monthly", "every 2 weeks", "weekly from 2026-01-01", "every 5th day of month", "every jan 5th", "daily in 2026"] as const;
function rule(style: Style): string {
  const automated = chance(0.5);
  const query = pick(QUERIES);
  let t = automated ? `=${query ? " " : ""}${query}\n` : `~ ${pick(PERIODS)}${chance(0.2) ? "  a description" : ""}\n`;
  for (let k = 0, n = int(4); k < n; k++) {
    const c = pick(COMMODITIES);
    const x = randomN();
    const star = automated && chance(0.4) ? "*" : "";
    const tail = pick(["", "", ` @ ${amount(pick(COMMODITIES), randomN(), style)}`, ` = ${amount(c, x, style)}`, " {3 EUR}", " ((x))"]);
    t += `    ${pick(["(budget)", "a", "[x]", "* b"])}  ${star}${amount(c, x, style)}${tail}${comment()}\n`;
  }
  return t;
}

// ───────────── prices ─────────────
/** `P` lines: dates 2026-01-01 to 06 (the same day twice sometimes), a time of day now and then, prices that are zero or negative now and then. */
function priceLines(count: number, commodities: readonly string[], style: Style): string {
  let t = "";
  for (let k = 0; k < count; k++) {
    const from = pick(commodities);
    const to = chance(0.95) ? pick(commodities.filter((c) => c !== from)) : from;
    const rate = chance(0.1) ? { v: 0n, dp: 0 } : randomN(pick([0, 1, 2, 5, 10]));
    const price = chance(0.9) && rate.v < 0n ? neg(rate) : rate;
    const time = chance(0.15) ? ` ${pick(["09:00", "10:30:15", "23:59"])}` : "";
    t += `P 2026-01-0${1 + int(6)}${time} ${from} ${amount(to, price, style)}\n`;
  }
  return t;
}

/** A random `--value` question: a date around the `P` lines, a commodity of the fuzzer's. */
function randomQuery(commodities: readonly string[], rand: () => number = r): Query {
  const day = Math.floor(rand() * 10);
  return { date: day === 0 ? "2025-12-31" : `2026-01-${String(day).padStart(2, "0")}`, commodity: (commodities[Math.floor(rand() * commodities.length)] as string).replace(/^"|"$/g, "") };
}

function journal(): { text: string; second?: string } {
  if (chance(0.3)) return balanceJournal();
  const { style, header } = fileStyle();
  let text = header;
  if (chance(0.2)) text += "D 1.00 EUR\n";
  if (chance(0.1)) text += "alias e = expenses\n";
  if (chance(0.1)) text += "apply account top\n";
  if (chance(0.45)) text += priceLines(1 + int(4), COMMODITIES, style);
  text += "\n";
  for (let k = 0, n = 1 + int(3); k < n; k++) {
    if (chance(0.25)) text += `${rule(style)}\n`;
    text += `${transaction(style)}\n`;
  }
  // Now and then a second file: directives must not reach it.
  const second = chance(0.15) ? `${transaction({ mark: ".", group: "" })}\n` : undefined;
  return second === undefined ? { text } : { text, second };
}

// ───────────── dense networks of prices ─────────────
const GRAPH_COMMODITIES = ["A", "B", "C", "D", "E", "F", "G", "H", "Z", "a", "EUR", "USD"] as const;
const GRAPH_RATES = ["2", "3", "7", "0.5", "1.25", "0.3333333333", "1000.5", "0", "-4", "1.000", "0.00000000005", "12345.6789", "0.1", "1.1", "0.07", "0.3"] as const;
const GRAPH_QUANTITIES = ["1", "3", "9", "0.9", "2.7", "0.207", "100", "-5", "0.01", "12345.678", "0.0000000009", "1.50"] as const;

/** 9 to 11 commodities, 1 to 16 prices among them, an amount of each commodity to value, and now and then a posting with several amounts. */
function graphJournal(): { text: string; used: string[] } {
  const pool = [...GRAPH_COMMODITIES];
  for (let k = pool.length - 1; k > 0; k--) {
    const j = int(k + 1);
    [pool[k], pool[j]] = [pool[j] as string, pool[k] as string];
  }
  const used = pool.slice(0, 9 + int(3));
  let text = "";
  for (let k = 0, n = 1 + int(16); k < n; k++) {
    const from = pick(used);
    const to = chance(0.95) ? pick(used.filter((c) => c !== from)) : from;
    text += `P 2026-01-0${1 + int(6)} ${from} ${pick(GRAPH_RATES)} ${to}\n`;
  }
  text += "\n2026-01-03 t\n";
  used.forEach((c, k) => {
    const priced = chance(0.15) ? ` @ ${pick(["2", "3.5"])} ${pick(used)}` : "";
    const lot = chance(0.1) ? " {1 EUR}" : "";
    text += `  (v${k})  ${pick(GRAPH_QUANTITIES)} ${c}${priced}${lot}\n`;
  });
  if (chance(0.5)) {
    // Several amounts in one posting: they must merge after conversion.
    text += `  a  ${pick(["1", "2.5"])} ${pick(used)}\n  a  ${pick(["3", "0.7"])} ${pick(used)}\n  b  ${pick(["-1", "-4.25"])} ${pick(used)}\n  c\n`;
  }
  return { text, used };
}

// ───────────── Beancount ─────────────
// `--multi` shares XX and YY with the hledger generator.
const BEAN_COMMODITIES = multi ? (["EUR", "USD", "XX", "YY", "CHF", "AAA", "BBB"] as const) : (["EUR", "USD", "CHF", "AAA", "BBB", "CCC", "DDD"] as const);
const BEAN_RATES = ["2", "3", "7", "0.5", "1.25", "0.3333333333", "1000.5", "0", "-4", "1.000", "0.00000000005", "12345.6789", "0.1", "1.1", "0.07", "0.3", "62.2", "35884.57"] as const;
// No tiny units and no cost of zero: interpolating those next to a cost is not what this asks about.
const BEAN_UNITS = ["1", "3", "9", "0.9", "2.50", "0.207", "100", "1.5", "2.25", "12345.678", "0.01", "10"] as const;
const BEAN_ACCOUNTS = ["Assets:A", "Assets:B", "Assets:C", "Assets:A:Sub"] as const;
const BEAN_LOT_ACCOUNTS = ["Assets:L1", "Assets:L2", "Assets:L2:Sub"] as const;

// ───────────── Beancount number expressions ─────────────
// Which numbers become expressions, and which, comes from this stream (like oddDigits): the journals a seed gives stay the same
// apart from the numbers it rewrites. Only the shapes ledgermill reads: no stacked signs, no tolerance that is a bare sum, no division
// by zero, operands of 20 characters or fewer, and always a blank around a binary operator (`2026-01-02` would be a date).
const re = rng(seed ^ 0x3c6ef372);
const rint = (n: number) => Math.floor(re() * n);
const rpick = <T>(xs: readonly T[]): T => xs[rint(xs.length)] as T;
const rchance = (p: number) => re() < p;
/** The share of the eligible numbers that are written as an expression. */
const EXPRESSION_RATE = 0.15;
const pow10 = (n: number) => 10n ** BigInt(n);
const randomUpTo = (max: bigint) => BigInt(Math.floor(re() * (Number(max) + 1)));

function parseN(text: string): N {
  const [whole = "", frac = ""] = text.replace(/^-/, "").split(".");
  const v = BigInt(whole + frac);
  return { v: text.startsWith("-") ? -v : v, dp: frac.length };
}
/** The fewest places that still show `x` exactly. */
function fewestPlaces(x: N): number {
  let { v, dp } = x;
  while (dp > 0 && v % 10n === 0n) {
    v /= 10n;
    dp--;
  }
  return dp;
}
/** A non-negative `x` at its places, at fewer (trailing zeros dropped) or at one more; now and then with digit groups. */
function operand(x: N): string {
  const p = fewestPlaces(x) + rint(x.dp - fewestPlaces(x) + 2);
  const v = p >= x.dp ? x.v * pow10(p - x.dp) : x.v / pow10(x.dp - p);
  return digits({ v, dp: p }, rchance(0.1) ? { mark: ".", group: "," } : PLAIN);
}

/** An expression of the same value as the number `text`, in one of several shapes, with or without parentheses. */
function exactExpression(text: string): string {
  const x = parseN(text);
  const negative = x.v < 0n;
  const m = negative ? -x.v : x.v;
  const at = (v: bigint): N => ({ v, dp: x.dp });
  const sign = negative ? "-" : "";
  const difference = (unary: boolean) => {
    // b - a (or -a + b) with b = x + a, so that b is not negative
    const a = (negative ? m : 0n) + BigInt(unary ? 1 + rint(10) : rint(10));
    return unary ? `-${operand(at(a))} + ${operand(at(x.v + a))}` : `${operand(at(x.v + a))} - ${operand(at(a))}`;
  };
  let body: string;
  let sum = false;
  const shape = rint(6);
  const k = rpick([2, 3, 4, 5, 8, 10]);
  if (shape === 0 || shape === 1) body = difference(shape === 1);
  else if (shape === 2) {
    sum = true;
    const a = randomUpTo(m);
    body = `${operand(at(a))} + ${operand(at(m - a))}`;
  } else if (shape === 3 && m % BigInt(k) === 0n) {
    // a product: the factor may have a place, which the result keeps
    const factor = `${k}${rchance(0.15) ? ".0" : ""}`;
    body = rchance(0.2) ? `${sign}${factor} * ${operand(at(m / BigInt(k)))}` : `${sign}${operand(at(m / BigInt(k)))} * ${factor}`;
  } else if (shape === 4) {
    // a quotient that is exact: the dividend is the value times the divisor
    body = `${sign}${operand(at(m * BigInt(k)))} / ${k}`;
  } else if (shape === 5 && m >= BigInt(k)) {
    // a + b * k: the product binds first
    sum = true;
    const b = randomUpTo(m / BigInt(k));
    body = `${operand(at(m - b * BigInt(k)))} + ${operand(at(b))} * ${k}`;
  } else body = difference(false);
  if (negative && sum) body = `-(${body})`;
  if (/[0-9.,]{21,}/.test(body)) return text;
  return rchance(0.7) ? `(${body})` : body;
}

/**
 * A positive quotient that is not exact (28 digits), or such a quotient plus or times a small number. Only where nothing
 * else is added to it: bean-check crashes (decimal.InvalidOperation, in the interpolation) when an elided amount needs more than
 * 28 digits, as the sum of such a quotient and a larger number does.
 */
function inexactExpression(negative: boolean): string {
  const d = rpick([3, 6, 7, 9, 11, 13]);
  const n = 1 + rint(99);
  const body = rpick([`${n} / ${d}`, `${n}.50 / ${d}`, `${n} / ${d} + ${1 + rint(9)}`, `${n} * ${1 + rint(9)} / ${d}`, `${n} / ${d} * ${d}`, `1 / ${d} / 100`]);
  return negative ? `-(${body})` : rchance(0.7) ? `(${body})` : body;
}

/** `text` for a number, or now and then an expression: of the same value, or (when `inexact`) a quotient that is not. */
function numberText(text: string, inexact = false): string {
  if (!rchance(EXPRESSION_RATE)) return text;
  return inexact && rchance(0.3) ? inexactExpression(text.startsWith("-")) : exactExpression(text);
}

/** `@ p` or `{p base}`, or now and then the total form (`@@ t`, `{{t base}}`) or an expression: the part after the operator. */
function priceText(units: string, price: string, base: string, total: "@@" | "{{", unit: "@" | "{"): string {
  const close = (open: string, n: string) => (open === "{" ? `{${n} ${base}}` : open === "{{" ? `{{${n} ${base}}}` : `${open} ${n} ${base}`);
  if (!rchance(EXPRESSION_RATE)) return close(unit, price);
  if (rchance(0.4)) {
    const u = parseN(units);
    const p = parseN(price);
    const t = digits({ v: u.v * p.v, dp: u.dp + p.dp }, PLAIN);
    return close(total, exactExpression(t));
  }
  return close(unit, exactExpression(price));
}

// ───────────── Beancount sales at a cost with a price (sellgains) ─────────────
// Lots bought on the first day, then sold or bought again with a price next to the cost, which is what `sellgains` looks at. The cash
// (or the gain, when the cash is left to work out) is what the price says rounded to some places and now and then moved by a few units of
// the last place, so that the proceeds match, miss within the limit of the plugin or miss beyond it. One posting is left out, so the
// transaction balances whatever the figures are. Never a price with no number (`@ EUR` next to a cost crashes the reference) and never a
// price in another currency than the cost. Its own stream, so that the journals a seed gives stay the same apart from these entries.
const rs = rng(seed ^ 0x5e11a9b3);
const sint = (n: number) => Math.floor(rs() * n);
const spick = <T>(xs: readonly T[]): T => xs[sint(xs.length)] as T;
const schance = (p: number) => rs() < p;
const SALE_UNITS = ["1", "2", "3", "5", "10", "0.5", "2.5", "7"] as const;
const SALE_PRICES = ["12", "12.5", "12.34", "0.8", "3", "4.5", "7.125", "3.333", "1.05"] as const;
const SALE_COSTS = ["3", "4.5", "1.25", "10", "2.50"] as const;
const SALE_FEES = ["0.5", "1", "0.25", "2.00", "3"] as const;

/**
 * How the proceeds of a sale stand to what its price says, by the limit the plugin allows (one unit of the last place of the coarsest
 * amount written in the currency, none when every amount is whole): `exact`, `within` it, `beyond` it, or `rest` for a total price that
 * does not divide (`-3 ... @@ 10 EUR`), whose per-unit price has 28 digits.
 */
type SaleClass = "exact" | "within" | "beyond" | "rest";

/** `x` at `dp` places, rounded half away from zero. */
function roundN(x: N, dp: number): N {
  if (dp >= x.dp) return { v: x.v * pow10(dp - x.dp), dp };
  const f = pow10(x.dp - dp);
  const q = ((x.v < 0n ? -x.v : x.v) + f / 2n) / f;
  return { v: x.v < 0n ? -q : q, dp };
}
const plusN = (a: N, b: N): N => {
  const dp = Math.max(a.dp, b.dp);
  return { v: roundN(a, dp).v + roundN(b, dp).v, dp };
};
const ZERO: N = { v: 0n, dp: 0 };

/** Where `delta` (proceeds minus expected) falls, given the amounts written in the price's currency. */
function classifySale(delta: N, written: readonly N[]): SaleClass {
  if (delta.v === 0n) return "exact";
  const places = written.map((x) => x.dp).filter((dp) => dp > 0);
  const limit: N = places.length > 0 ? { v: 1n, dp: Math.min(...places) } : ZERO;
  const dp = Math.max(delta.dp, limit.dp);
  const size = roundN(delta, dp).v;
  return (size < 0n ? -size : size) <= roundN(limit, dp).v ? "within" : "beyond";
}

/**
 * One to two lots bought on 2026-01-01 and one to three sales of them (or purchases written with a price) on the days after, or null
 * (four journals in ten have none): the accounts to open, the entries and how each sale stands.
 */
function saleBlock(used: readonly string[]): { opens: string[]; text: string; classes: SaleClass[] } | null {
  if (!schance(0.6)) return null;
  // `X` is read only before a space or a line end, so it is refused in a cost.
  const pool = used.filter((u) => u !== "X");
  const lots = Array.from({ length: 1 + sint(2) }, (_, g) => {
    const commodity = spick(pool);
    return { account: `Assets:S${g + 1}`, commodity, base: spick(pool.filter((u) => u !== commodity)), cost: spick(SALE_COSTS) };
  });
  const opens = new Set<string>(["Income:Gains"]);
  const classes: SaleClass[] = [];
  let text = "";
  for (const [g, l] of lots.entries()) {
    opens.add(l.account);
    text += `2026-01-01 * "lot${g}"\n  ${l.account}  1000 ${l.commodity} {${l.cost} ${l.base}}\n  Equity:O\n\n`;
  }
  for (let k = 0, n = 1 + sint(3); k < n; k++) {
    const purchase = schance(0.15);
    const lot = spick(lots);
    const commodity = purchase ? spick(pool) : lot.commodity;
    const base = purchase ? spick(pool.filter((u) => u !== commodity)) : lot.base;
    const cost = purchase ? spick(SALE_COSTS) : lot.cost;
    const account = purchase ? "Assets:P" : lot.account;
    let unitsText: string = spick(SALE_UNITS);
    const priceText = spick(SALE_PRICES);
    // What the price says the units are worth, then what the cash should be: a sale brings it in, a purchase pays it out.
    let worth: N;
    let annotation: string;
    let rest = false;
    const form = sint(100);
    if (form < 6) {
      unitsText = spick(["3", "7"]);
      const total = spick(["10", "100", "1"]);
      worth = parseN(total);
      annotation = `@@ ${total} ${base}`;
      rest = true;
    } else {
      worth = mul(parseN(unitsText), parseN(priceText));
      // A negative price next to a cost is a booking error of the reference that keeps the transaction.
      annotation = form < 26 ? `@@ ${digits(worth, PLAIN)} ${base}` : form < 30 ? `@ -${priceText} ${base}` : `@ ${priceText} ${base}`;
    }
    const ideal = purchase ? neg(worth) : worth;
    const units = parseN(unitsText);
    const signed: N = purchase ? units : neg(units);
    // `{}` is ambiguous when another file holds a lot of the same commodity at another cost.
    const spec = purchase ? `{${cost} ${base}}` : spick([`{${cost} ${base}}`, `{${cost} ${base}}`, `{${cost} ${base}, 2026-01-01}`, ...(multi ? [] : ["{}"])]);
    const d = spick([0, 1, 2, 2, 3]);
    const roll = rs();
    const off = BigInt(roll < 0.5 ? 0 : roll < 0.7 ? 1 : roll < 0.9 ? 2 : 3 + sint(3)) * (schance(0.5) ? 1n : -1n);
    const moved = (x: N): N => plusN(roundN(x, d), { v: off, dp: d });
    text += `2026-01-0${2 + sint(5)} * "${purchase ? "p" : "s"}${k}"\n  ${account}  ${digits(signed, PLAIN)} ${commodity} ${spec} ${annotation}\n`;
    const cashAccount = spick(BEAN_ACCOUNTS);
    let delta: N;
    let written: N[];
    if (schance(0.7)) {
      // The cash is written, the gain is left to work out; a fee in front of it now and then.
      const fee = schance(0.25) ? spick(SALE_FEES) : null;
      const feeN = fee === null ? ZERO : parseN(fee);
      const cash = moved(plusN(ideal, neg(feeN)));
      text += `  ${cashAccount}  ${digits(cash, PLAIN)} ${base}\n`;
      if (fee !== null) text += `  Expenses:Fees  ${fee} ${base}\n`;
      text += "  Income:Gains\n";
      delta = plusN(plusN(cash, feeN), neg(ideal));
      written = fee === null ? [cash] : [cash, feeN];
    } else {
      // The gain is written, the cash is left to work out.
      const gain = moved(neg(plusN(mul(signed, parseN(cost)), ideal)));
      text += `  Income:Gains  ${digits(gain, PLAIN)} ${base}\n  ${cashAccount}\n`;
      delta = plusN(neg(plusN(mul(signed, parseN(cost)), ideal)), neg(gain));
      written = [gain];
    }
    if (purchase) opens.add(account);
    if (text.includes("Expenses:Fees")) opens.add("Expenses:Fees");
    text += "\n";
    if (!purchase) classes.push(rest ? "rest" : classifySale(delta, written));
  }
  return { opens: [...opens], text, classes };
}

/**
 * A Beancount journal that bean-check accepts: prices of random pairs on random days (out of order, twice a day,
 * zero and negative now and then, one in 2099 now and then), and transactions whose postings are plain units of
 * either sign, units bought at a cost, or units with a price; `Equity:O` takes the rest. A cost is never negative and
 * units at a cost never zero or negative (booking errors are not what this asks about).
 */
function beanJournal(): { text: string; used: string[] } {
  const used: string[] = BEAN_COMMODITIES.filter(() => chance(0.8));
  if (used.length < 3) used.push("EUR", "USD", "AAA");
  // Now and then the pool has X, which bean-check reads only before a space or a line end: fine as units or after a
  // price, refused in a cost (`{3 X}`). Its own stream (like oddDigits), so that the other journals of a seed stay the same.
  if (!multi && rx() < 0.3) used.push("X");
  const others = (c: string) => used.filter((u) => u !== c);
  let text = 'option "operating_currency" "EUR"\n';
  // An account of its own for a balance assertion on a number that is an expression (see the end).
  const asserted = rchance(0.25);
  const sale = saleBlock(used);
  lastSales = sale?.classes ?? [];
  for (const a of [...BEAN_ACCOUNTS, ...BEAN_LOT_ACCOUNTS, "Equity:O", ...(asserted ? ["Assets:Z"] : []), ...(sale?.opens ?? [])]) text += `2026-01-01 open ${a}\n`;
  text += "\n";
  for (let k = 0, n = int(14); k < n; k++) {
    const from = pick(used);
    const to = pick(others(from));
    const day = chance(0.05) ? "2099-01-01" : `2026-01-0${1 + int(6)}`;
    const rate = pick(BEAN_RATES);
    text += `${day} price ${from} ${numberText(chance(0.1) ? rate.replace(/^-/, "") : rate, true)} ${to}\n`;
  }
  text += "\n";
  for (let k = 0, n = 1 + int(5); k < n; k++) {
    text += `2026-01-0${1 + int(6)} * "t${k}"\n`;
    // One currency is left to the elided posting: costs and prices are in `base`, and plain units of another commodity
    // come with their offset. Several residual currencies, and lots next to plain units of their commodity in one
    // account, are booking shapes the transactions comparison owns, not what these reads ask about.
    const base = pick(used);
    const nonBase = used.filter((u) => u !== base);
    for (let p = 0, m = 1 + int(4); p < m; p++) {
      const c = pick(nonBase);
      const account = pick(BEAN_ACCOUNTS);
      const units = pick(BEAN_UNITS);
      const roll = r();
      if (roll < 0.3) {
        const lotAccount = pick(BEAN_LOT_ACCOUNTS);
        const cost = pick(["3", "4.5", "1.25", "0.1", "2"]);
        text += `  ${lotAccount}  ${numberText(units)} ${c} ${priceText(units, cost, base, "{{", "{")}\n`;
      } else if (roll < 0.4) text += `  ${account}  ${numberText(units)} ${c} ${priceText(units, pick(["2", "3.5", "0.8"]), base, "@@", "@")}\n`;
      else if (roll < 0.7) {
        const sign = chance(0.4) ? "-" : "";
        text += `  ${account}  ${numberText(sign + units)} ${c}\n  Equity:O  ${numberText((sign ? "" : "-") + units)} ${c}\n`;
      } else {
        const sign = chance(0.4) ? "-" : "";
        text += `  ${account}  ${numberText(sign + units)} ${base}\n`;
      }
    }
    text += "  Equity:O\n\n";
  }
  if (sale) text += sale.text;
  if (asserted) {
    // EUR put into Assets:Z, then asserted: both numbers have the same value (or are the same quotient), so the assertion holds.
    const value = rpick(BEAN_UNITS);
    const quotient = rchance(0.2) ? inexactExpression(false) : null;
    const tolerance = rchance(0.3) ? ` ~ (${rpick(["1 / 100", "1 / 1000", "5 / 100", "0.5 * 0.1"])})` : "";
    text += `2026-01-02 * "z"\n  Assets:Z  ${quotient ?? exactExpression(value)} EUR\n  Equity:O\n\n`;
    text += `2026-01-08 balance Assets:Z  ${quotient ?? exactExpression(value)}${tolerance} EUR\n`;
  }
  return { text: withPlugins(text, used), used };
}

// ───────────── Beancount built-in plugins ─────────────
// Use only supported plugins without configuration strings. Separate streams keep plugin choices
// from changing the journal entries and queries generated for a seed.
const rg = rng(seed ^ 0x7a3b19d5);
const gint = (n: number) => Math.floor(rg() * n);
const gchance = (p: number) => rg() < p;
const IMPLICIT_PRICES = 'plugin "beancount.plugins.implicit_prices"';
const AUTO_ACCOUNTS = 'plugin "beancount.plugins.auto_accounts"';
const NO_DUPLICATES = 'plugin "beancount.plugins.noduplicates"';
const SELL_GAINS = 'plugin "beancount.plugins.sellgains"';
const CHECK_COMMODITY = 'plugin "beancount.plugins.check_commodity"';
// Its own stream too: which currencies get a `commodity` directive.
const rk = rng(seed ^ 0x5c1e0f93);
const kint = (n: number) => Math.floor(rk() * n);
// Its own stream too: the same-day price entries and the `unique_prices` lines, added after everything else so that the rest of a seed's journal stays.
const ru = rng(seed ^ 0x2b7e1516);
const uint = (n: number) => Math.floor(ru() * n);
const uchance = (p: number) => ru() < p;
const upick = <T>(xs: readonly T[]): T => xs[uint(xs.length)] as T;
const UNIQUE_PRICES = 'plugin "beancount.plugins.unique_prices"';
const LEAFONLY = 'plugin "beancount.plugins.leafonly"';
const rl = rng(seed ^ 0xa739b6d1);
const leafInt = (n: number) => Math.floor(rl() * n);
/** How many Beancount journals had each plugin on, for the summary. */
const pluginRuns = {
  journals: 0,
  implicitPrices: 0,
  implicitPricesTwice: 0,
  autoAccounts: 0,
  opensDropped: 0,
  allOpensDropped: 0,
  noDuplicates: 0,
  noDuplicatesTwice: 0,
  copies: 0,
  copiesFromAnotherFile: 0,
  sellGains: 0,
  sellGainsTwice: 0,
  checkCommodity: 0,
  checkCommodityTwice: 0,
  // Journals with the plugin and a currency of their own that no directive declares, counted before copies are added; a copy from
  // another file, or a directive in a later file of a set, can change what the plugin reports.
  checkCommodityOwnUndeclared: 0,
  commodityDirectives: 0,
  leafOnly: 0,
  leafOnlyTwice: 0,
  leafOnlyWithIncludes: 0,
  uniquePrices: 0,
  uniquePricesTwice: 0,
  uniquePricesAfterImplicit: 0,
  uniquePricesBeforeImplicit: 0,
  uniquePricesWithGroups: 0,
  groups: 0,
  groupsDisagreeing: 0,
  groupsScaleOnly: 0,
  groupsAtImplicit: 0,
  groupsAtImplicitDiffering: 0,
  groupsOnPreviousFile: 0,
  sales: { exact: 0, within: 0, beyond: 0, rest: 0 } as Record<SaleClass, number>,
};
/** How the sales of the journal built just now stand (see `saleBlock`), for the summary when it has the plugin. */
let lastSales: SaleClass[] = [];
/** The journal built just before, for a copy of one of its entries (a copy in another file of a set). */
let previousJournal = "";
/** The currencies with a `commodity` directive in the journals of this set (a second one is an error of its own, which these journals avoid). */
const declared = new Set<string>();
/** The day and pair of the same-day price groups of the previous file of this set, so that a group of the next file can meet one across files. */
let lastGroups: { day: string; from: string; to: string }[] = [];

/** `line` before a random top-level line of `text` (drawn with `int`): never between a transaction's header and its postings. */
function insertTopLevel(text: string, line: string, int: (n: number) => number = gint): string {
  const lines = text.split("\n");
  const spots = Array.from({ length: lines.length }, (_, i) => i).filter((i) => !/^\s+\S/.test(lines[i] ?? ""));
  lines.splice(spots[int(spots.length)] ?? 0, 0, line);
  return lines.join("\n");
}

/**
 * One entry of `text` written again at a random top-level position: a whole transaction (the postings out of order now and
 * then), a `price` (which the plugin does not report), an `open` or the `balance` line. In a set of files the entry is now and
 * then one of the journal built before this one.
 */
function withCopy(text: string): string {
  const fromOther = multi && previousJournal !== "" && gchance(0.4);
  const source = fromOther ? previousJournal : text;
  const lines = source.split("\n");
  const roll = gint(20);
  let copy: string[];
  if (roll < 14) {
    const starts = lines.flatMap((l, i) => (/^2026-01-0\d \* /.test(l) ? [i] : []));
    const at = starts[gint(starts.length)];
    if (at === undefined) return text;
    let end = at + 1;
    while (end < lines.length && /^\s+\S/.test(lines[end] ?? "")) end++;
    copy = lines.slice(at, end);
    // The postings in another order: the plugin compares them as a multiset.
    if (gchance(0.4)) copy = [copy[0] ?? "", ...copy.slice(1).reverse()];
  } else {
    const kinds = roll < 17 ? / price / : roll < 19 ? /^2026-01-01 open / : /^2026-01-0\d balance /;
    const pool = lines.filter((l) => kinds.test(l));
    const one = pool[gint(pool.length)];
    if (one === undefined) return text;
    copy = [one];
  }
  pluginRuns.copies++;
  if (fromOther) pluginRuns.copiesFromAnotherFile++;
  return insertTopLevel(text, copy.join("\n"));
}

/**
 * `commodity` directives, at random top-level lines and dates (the date does not matter), for some of the currencies `text` uses:
 * all of them, none or each with a chance, so that `check_commodity` has findings in some journals and none in others. A currency is
 * declared once per set (a second directive is a duplicate). Returns the currencies the journal uses that are still undeclared.
 */
function withCommodities(text: string, used: string[]): { text: string; undeclared: number } {
  // The operating_currency option names EUR whatever the transactions use; it is not a use.
  const body = text.replace(/^option .*$/m, "");
  const uses = [...new Set(used)].filter((c) => new RegExp(`(?<![A-Za-z0-9'._-])${c}(?![A-Za-z0-9'._-])`).test(body));
  const roll = rk();
  const chanceOf = [1, 0, 0.6][roll < 0.2 ? 0 : roll < 0.4 ? 1 : 2] ?? 0.6;
  let out = text;
  for (const c of uses) {
    if (declared.has(c) || rk() >= chanceOf) continue;
    declared.add(c);
    pluginRuns.commodityDirectives++;
    out = insertTopLevel(out, `2026-01-0${1 + kint(6)} commodity ${c}`, kint);
  }
  return { text: out, undeclared: uses.filter((c) => !declared.has(c)).length };
}

/** Rates by value, each written at several places: the same family is one rate (`100.0` and `100.00`), two families disagree. All short, far under the 22-character limit. */
const RATE_FAMILIES = [["100", "100.0", "100.00"], ["0.5", "0.50", "0.500"], ["2", "2.0", "2.000"], ["1.25", "1.250"], ["0", "0.00", "-0"], ["7", "7.0"], ["-4", "-4.0"], ["0.1", "0.10", "0.1000"]] as const;
/** The value of a plain decimal, as a string that is the same for the same value whatever the places. */
function valueKey(text: string): string {
  let { v, dp } = parseN(text);
  while (dp > 0 && v % 10n === 0n) {
    v /= 10n;
    dp--;
  }
  return `${v}e${dp}`;
}
/** The same number at other places: one more zero. */
const otherPlaces = (rate: string) => (rate.includes(".") ? `${rate}0` : `${rate}.00`);

/** `total / units` as a decimal text when it ends within 12 places (the units' sign does not count), else undefined. */
function perUnit(total: string, units: string): string | undefined {
  const split = (n: string) => {
    const [whole = "", fraction = ""] = n.replace("-", "").split(".");
    return { v: BigInt(whole + fraction), dp: BigInt(fraction.length) };
  };
  const t = split(total);
  const u = split(units);
  if (u.v === 0n) return undefined;
  const numerator = t.v * 10n ** u.dp;
  const denominator = u.v * 10n ** t.dp;
  for (let places = 0; places <= 12; places++) {
    const scaled = numerator * 10n ** BigInt(places);
    if (scaled % denominator !== 0n) continue;
    const q = (scaled / denominator).toString().padStart(places + 1, "0");
    return places === 0 ? q : `${q.slice(0, -places)}.${q.slice(-places)}`;
  }
  return undefined;
}

/**
 * The prices that `implicit_prices` makes from a transaction of `text`, with the day of its transaction: a posting's price annotation
 * (`@ R BASE`, or `@@ T BASE`, per unit), else the cost of a posting that buys (`{R BASE}`, `{{T BASE}}`, with a date or a label after it).
 * Only plain numbers: an expression or a rate that does not end within 12 places is not a candidate.
 */
function implicitCandidates(text: string): { day: string; from: string; to: string; rate: string }[] {
  const found: { day: string; from: string; to: string; rate: string }[] = [];
  let day = "";
  for (const line of text.split("\n")) {
    const header = /^(\d{4}-\d\d-\d\d) [*!]/.exec(line);
    if (header) {
      day = header[1] ?? "";
      continue;
    }
    const m = /^\s+\S+\s+(-?[\d.]+) (\S+)(?: \{(\{)?([\d.]+) (\S+?)(?:, [^}]*)?\}\}?)?(?: (@@?) ([\d.]+) (\S+))?$/.exec(line);
    if (!m || !day) continue;
    const [, units = "", from = "", totalCost, cost = "", costBase = "", mark, price = "", priceBase = ""] = m;
    if (mark) {
      const rate = mark === "@@" ? perUnit(price, units) : price;
      if (rate !== undefined) found.push({ day, from, to: priceBase, rate });
    } else if (cost !== "" && !units.startsWith("-")) {
      const rate = totalCost ? perUnit(cost, units) : cost;
      if (rate !== undefined) found.push({ day, from, to: costBase, rate });
    }
  }
  return found;
}

/**
 * Six journals in ten get one to three `price` groups of two to four entries on one day for one pair, at random top-level lines, so that
 * `unique_prices` has something to compare: all one rate at different places (`100.0`, `100.00`: no error), or two rates (an error).
 * Some groups sit on the day and pair of a price annotation or a cost (`implicit_prices` makes an entry there, which the plugin sees
 * only when its line is after the `implicit_prices` line), some on a pair of the previous file of a set.
 */
function withPriceGroups(text: string, used: string[]): { text: string; groups: number } {
  if (!uchance(0.6)) return { text, groups: 0 };
  const implicit = implicitCandidates(text);
  const here: { day: string; from: string; to: string }[] = [];
  let out = text;
  const n = 1 + uint(3);
  for (let g = 0; g < n; g++) {
    let [day, from, to] = [`2026-01-0${1 + uint(6)}`, upick(used), ""];
    to = upick(used.filter((u) => u !== from));
    let rates: string[];
    const roll = uchance(0.35) ? 0 : uchance(0.4) ? 1 : 2;
    const candidate = roll === 0 && implicit.length > 0 ? upick(implicit) : undefined;
    if (candidate) {
      ({ day, from, to } = candidate);
      rates = Array.from({ length: 1 + uint(2) }, () => (uchance(0.5) ? otherPlaces(candidate.rate) : upick(upick(RATE_FAMILIES))));
      pluginRuns.groupsAtImplicit++;
      if (rates.some((r) => valueKey(r) !== valueKey(candidate.rate))) pluginRuns.groupsAtImplicitDiffering++;
    } else {
      const previous = multi && roll === 1 ? lastGroups : [];
      if (previous.length > 0) {
        ({ day, from, to } = upick(previous));
        pluginRuns.groupsOnPreviousFile++;
      }
      const first = upick(RATE_FAMILIES);
      const other = upick(RATE_FAMILIES.filter((f) => f !== first));
      const mixed = uchance(0.6);
      rates = Array.from({ length: 2 + uint(3) }, () => upick(mixed && uchance(0.5) ? other : first));
      if (new Set(rates.map(valueKey)).size > 1) pluginRuns.groupsDisagreeing++;
      else if (new Set(rates).size > 1) pluginRuns.groupsScaleOnly++;
    }
    pluginRuns.groups++;
    here.push({ day, from, to });
    for (const rate of rates) out = insertTopLevel(out, `${day} price ${from} ${rate} ${to}`, uint);
  }
  lastGroups = here;
  return { text: out, groups: n };
}

/** Four journals in ten get the `unique_prices` line (now and then twice) at a random top-level line, after the price groups are in. */
function withUniquePrices(text: string, used: string[]): string {
  const withGroups = withPriceGroups(text, used);
  let out = withGroups.text;
  if (!uchance(0.4)) return out;
  pluginRuns.uniquePrices++;
  if (withGroups.groups > 0) pluginRuns.uniquePricesWithGroups++;
  out = insertTopLevel(out, UNIQUE_PRICES, uint);
  if (uchance(0.12)) {
    pluginRuns.uniquePricesTwice++;
    out = insertTopLevel(out, UNIQUE_PRICES, uint);
  }
  // Which of the two plugins runs first decides whether the plugin sees the entries `implicit_prices` makes.
  const lines = out.split("\n");
  const at = (line: string) => lines.flatMap((l, i) => (l === line ? [i] : []));
  const [implicit, unique] = [at(IMPLICIT_PRICES), at(UNIQUE_PRICES)];
  if (implicit.length > 0) {
    if (Math.min(...implicit) < Math.min(...unique)) pluginRuns.uniquePricesAfterImplicit++;
    if (Math.max(...implicit) > Math.max(...unique)) pluginRuns.uniquePricesBeforeImplicit++;
  }
  return out;
}

/**
 * Now and then (one journal in four each) a plugin line at a random position; `implicit_prices` is now and then written twice (it
 * runs once per line, so its entries repeat). With `auto_accounts` on, some or all `open` lines go: the plugin opens the accounts,
 * the journal stays valid. Without the plugin no `open` is dropped, so the journals stay as valid as before.
 */
function withPlugins(text: string, used: string[]): string {
  pluginRuns.journals++;
  if (!multi) declared.clear();
  let out = text;
  if (gchance(0.25)) {
    pluginRuns.implicitPrices++;
    out = insertTopLevel(out, IMPLICIT_PRICES);
    if (gchance(0.15)) {
      pluginRuns.implicitPricesTwice++;
      out = insertTopLevel(out, IMPLICIT_PRICES);
    }
  }
  if (gchance(0.25)) {
    pluginRuns.autoAccounts++;
    if (gchance(0.7)) {
      const all = gchance(0.4);
      const before = out;
      out = out
        .split("\n")
        .filter((l) => !/^2026-01-01 open /.test(l) || !(all || gchance(0.5)))
        .join("\n");
      if (out !== before) {
        if (all) pluginRuns.allOpensDropped++;
        else pluginRuns.opensDropped++;
      }
    }
    out = insertTopLevel(out, AUTO_ACCOUNTS);
  }
  if (gchance(0.3)) {
    pluginRuns.noDuplicates++;
    out = insertTopLevel(out, NO_DUPLICATES);
    // It runs once per line: each line reports the same copies again.
    if (gchance(0.15)) {
      pluginRuns.noDuplicatesTwice++;
      out = insertTopLevel(out, NO_DUPLICATES);
    }
  }
  if (gchance(0.3)) {
    pluginRuns.sellGains++;
    out = insertTopLevel(out, SELL_GAINS);
    // It runs once per line: each line reports the same sales again.
    if (gchance(0.15)) {
      pluginRuns.sellGainsTwice++;
      out = insertTopLevel(out, SELL_GAINS);
    }
    for (const c of lastSales) pluginRuns.sales[c]++;
  }
  // Declared or not whatever the plugin does, so that a `commodity` directive is also seen to change nothing without it.
  const withDirectives = withCommodities(out, used);
  out = withDirectives.text;
  if (gchance(0.3)) {
    pluginRuns.checkCommodity++;
    out = insertTopLevel(out, CHECK_COMMODITY);
    // It runs once per line: each line reports the same currencies again.
    if (gchance(0.15)) {
      pluginRuns.checkCommodityTwice++;
      out = insertTopLevel(out, CHECK_COMMODITY);
    }
    if (withDirectives.undeclared > 0) pluginRuns.checkCommodityOwnUndeclared++;
  }
  // Copies also without the plugin (nothing is reported then), and more of them with it.
  const copies = gchance(0.5) ? 1 + gint(3) : 0;
  for (let k = 0; k < copies; k++) out = withCopy(out);
  out = withUniquePrices(out, used);
  previousJournal = out;
  return out;
}

// Rename only after the generators have finished matching opens and postings by account.
const rootChoice = rng(seed ^ 0x98c44329);
function withRootNames(text: string): string {
  switch (Math.floor(rootChoice() * 10)) {
    case 0:
      return 'option "name_assets" "Épargne"\n' + text.replaceAll(/\bAssets:/g, "Épargne:");
    case 1:
      return 'option "name_assets" "Biens"\noption "name_equity" "Biens"\n' + text.replaceAll(/\b(?:Assets|Equity):/g, "Biens:");
    case 2:
      return 'option "name_assets" "Equity"\noption "name_equity" "Assets"\n' +
        text.replaceAll(/\b(?:Assets|Equity):/g, (root) => root === "Assets:" ? "Equity:" : "Assets:");
    case 3:
      return 'option "name_assets" "Act\\ifs"\n' + text.replaceAll(/\bAssets:/g, "Actifs:");
    default:
      return text;
  }
}

function withLeafOnly(text: string, hasIncludes = false): string {
  if (rl() >= 0.4) return text;
  pluginRuns.leafOnly++;
  if (hasIncludes) pluginRuns.leafOnlyWithIncludes++;
  const out = insertTopLevel(text, LEAFONLY, leafInt);
  if (rl() >= 0.15) return out;
  pluginRuns.leafOnlyTwice++;
  return insertTopLevel(out, LEAFONLY, leafInt);
}

// Digits other than 0-9 (Arabic-Indic, Persian, Devanagari, fullwidth, superscript, mathematical): the parser panicked on
// some. Its own stream, so that the journals a seed gives stay the same.
const ODD_DIGITS = ["١", "٢", "۴", "०", "１", "２", "¹", "²", "𝟙", "๓"] as const;
const rd = rng(seed ^ 0x2f6b9c1d);
const rx = rng(seed ^ 0x411a3c55);

/** Now and then (one journal in five) one ASCII digit of the text, in a date, a number or a name, becomes another digit. */
function oddDigits(text: string): string {
  if (rd() >= 0.2) return text;
  const at = [...text.matchAll(/[0-9]/g)].map((m) => m.index);
  const i = at[Math.floor(rd() * at.length)];
  if (i === undefined) return text;
  return text.slice(0, i) + (ODD_DIGITS[Math.floor(rd() * ODD_DIGITS.length)] as string) + text.slice(i + 1);
}

// ───────────── Beancount file ends ─────────────
// A line at the margin starting with `!`, `&`, `?`, `%` or `:` and another character is a comment. The parser underneath mostly
// rejects one by itself on the first line or on a last line without a newline, so the files get them there, with text that would
// change the result if it were read. Added to the finished text, so that nothing is inserted before, after or from these lines. Its own
// stream, so that the journals a seed gives stay the same apart from these lines (and the line ends of a CRLF file).
const rm = rng(seed ^ 0x1c69b3f7);
const rFinalCr = rng(seed ^ 0x561df659);
const mpick = <T>(xs: readonly T[]): T => xs[Math.floor(rm() * xs.length)] as T;
const mchance = (p: number) => rm() < p;
const MARGIN_MARKS = ["!", "&", "?", "%", ":"] as const;
const MARGIN_TEXTS = ["a note", 'say "hi', "12.50 EUR", "2026-01-01 open Assets:A", "2026-01-06 price EUR 9 USD", 'include "x.bean"'] as const;
const marginComment = () => `${mpick(MARGIN_MARKS)}${mchance(0.5) ? " " : ""}${mpick(MARGIN_TEXTS)}`;
/** How many of each were written, for the summary. */
const marginRuns = { files: 0, first: 0, lastEnded: 0, lastOpen: 0, crlf: 0 };

/** Vary the margin comments and line endings without changing the generated entries. */
function withBeanFileEnds(text: string): string {
  marginRuns.files++;
  const first = mchance(0.2);
  const last = mchance(0.3);
  if (!first && !last) {
    if (multi || rFinalCr() >= 0.2) return text;
    // Put the CR immediately after the final entry, not on a trailing blank line.
    const body = text.replace(/\n+$/, "");
    return `${rFinalCr() < 0.25 ? body.replaceAll("\n", "\r\n") : body}\r`;
  }
  let out = text;
  if (first) {
    marginRuns.first++;
    out = `${marginComment()}\n${out}`;
  }
  if (last) {
    // Now and then right after the last entry, without the blank line.
    if (mchance(0.5)) out = out.replace(/\n+$/, "\n");
    const ended = mchance(0.5);
    if (ended) marginRuns.lastEnded++;
    else marginRuns.lastOpen++;
    out += `${marginComment()}${ended ? "\n" : ""}`;
  }
  if (!mchance(0.25)) return out;
  marginRuns.crlf++;
  return out.replaceAll("\n", "\r\n");
}

// ───────────── Beancount, pairs priced both ways ─────────────
// Rates whose inverse is not a short decimal (1/3, 1/7, 1/11, 1/0.3 ...), and a few exact ones (the rule hides on those). No zero:
// a zero in a pair priced both ways is refused (`price-both-ways`), which is a SKIP and says nothing about the rule.
const BOTH_WAYS_RATES = ["3", "7", "11", "0.3", "13", "6", "0.7", "1.1", "2.5", "1.7", "9", "0.15", "2", "4", "0.5"] as const;

/**
 * A Beancount journal of 3 or 4 commodities and up to 9 `price` directives: two or three pairs priced in both directions
 * (one to three prices each way), the others one way. The prices come in any order and on any of six days, the same
 * day twice now and then. Plain holdings in each commodity are there for `value()` and `holdings()` to value.
 */
function bothWaysJournal(): { text: string; used: string[] } {
  const pool = [...BEAN_COMMODITIES];
  for (let k = pool.length - 1; k > 0; k--) {
    const j = int(k + 1);
    [pool[k], pool[j]] = [pool[j] as string, pool[k] as string];
  }
  const used = pool.slice(0, 3 + int(2));
  const pairs: [string, string][] = [];
  for (const a of used) for (const b of used) if (a < b) pairs.push([a, b]);
  for (let k = pairs.length - 1; k > 0; k--) {
    const j = int(k + 1);
    [pairs[k], pairs[j]] = [pairs[j] as [string, string], pairs[k] as [string, string]];
  }
  const both = 2 + int(2);
  const prices: string[] = [];
  pairs.forEach(([a, b], k) => {
    const way = (from: string, to: string, n: number) => {
      for (let i = 0; i < n; i++) prices.push(`2026-01-0${1 + int(6)} price ${from} ${pick(BOTH_WAYS_RATES)} ${to}`);
    };
    if (k < both) {
      way(a, b, 1 + int(3));
      way(b, a, 1 + int(3));
    } else if (k < both + 2 && chance(0.7)) way(...(chance(0.5) ? [a, b] : [b, a]), 1 + int(2));
  });
  for (let k = prices.length - 1; k > 0; k--) {
    const j = int(k + 1);
    [prices[k], prices[j]] = [prices[j] as string, prices[k] as string];
  }
  let text = 'option "operating_currency" "EUR"\n';
  for (const a of [...BEAN_ACCOUNTS, "Equity:O"]) text += `2026-01-01 open ${a}\n`;
  text += `\n${prices.slice(0, 9).join("\n")}\n\n`;
  for (let k = 0, n = 1 + int(3); k < n; k++) {
    text += `2026-01-0${1 + int(6)} * "t${k}"\n`;
    for (const c of used) {
      if (!chance(0.7)) continue;
      const units = `${chance(0.2) ? "-" : ""}${pick(BEAN_UNITS)}`;
      text += `  ${pick(BEAN_ACCOUNTS)}  ${units} ${c}\n  Equity:O  ${units.startsWith("-") ? units.slice(1) : `-${units}`} ${c}\n`;
    }
    text += "\n";
  }
  return { text, used };
}

// ───────────── sets of several ledgers ─────────────
const MULTI_COMMODITIES = ["EUR", "USD", "XX", "YY"] as const;

/** 2 to 4 files made by the generators above, one Beancount at least, in a shuffled manifest order: the names and the texts. */
function multiSet(k: number): { name: string; text: string }[] {
  // A copy comes from a file of this set, never from the one before it.
  previousJournal = "";
  lastGroups = [];
  declared.clear();
  const n = 2 + int(3);
  const bean = Array.from({ length: n }, () => chance(0.55));
  if (!bean.includes(true)) bean[int(n)] = true;
  const files: { ext: string; text: string }[] = [];
  for (const isBean of bean) {
    if (isBean) files.push({ ext: "beancount", text: beanJournal().text });
    else {
      const j = journal();
      files.push({ ext: "journal", text: j.text });
      if (j.second !== undefined && files.length < 4) files.push({ ext: "journal", text: j.second });
    }
  }
  for (let i = files.length - 1; i > 0; i--) {
    const m = int(i + 1);
    [files[i], files[m]] = [files[m] as (typeof files)[number], files[i] as (typeof files)[number]];
  }
  leaveOpensToFirst(files);
  // The first Beancount file is the reference root. Its plugin can see postings in the other files.
  const beans = files.filter((f) => f.ext === "beancount");
  const [root] = beans;
  if (root) root.text = withLeafOnly(root.text, beans.length > 1);
  return files.map((f, i) => ({ name: `multi${k}-${i}.${f.ext}`, text: f.ext === "beancount" ? withBeanFileEnds(f.text) : f.text }));
}

/**
 * The Beancount files are one ledger: each opens the same accounts, so most of the files after the first leave their opens to it, but only
 * those the first one opens too (`Assets:Z` is in some files only). The others keep them, and the duplicate is the reference's first error,
 * at the same file and line as ours.
 */
function leaveOpensToFirst(files: { ext: string; text: string }[]): void {
  const firstBean = files.findIndex((o) => o.ext === "beancount");
  const opens = (text: string) => text.match(/^2026-01-01 open .*\n/gm) ?? [];
  const rootOpens = new Set(opens(files[firstBean]?.text ?? ""));
  for (const [i, f] of files.entries())
    if (f.ext === "beancount" && i !== firstBean && chance(0.8)) for (const line of opens(f.text)) if (rootOpens.has(line)) f.text = f.text.replace(line, "");
}

/** The Beancount files of one mixed include tree (includes-fuzz.ts), one ledger as in `multiSet`. */
function beanFiles(n: number): string[] {
  previousJournal = "";
  lastGroups = [];
  declared.clear();
  const files = Array.from({ length: n }, () => ({ ext: "beancount", text: beanJournal().text }));
  leaveOpensToFirst(files);
  return files.map((f) => withBeanFileEnds(f.text));
}

function generatedCloseTree(i: number, roll: (n: number) => number): { tree: BeanTree; repeated: boolean } {
  const name = `close-tree-${seed}-${i}`;
  const main = "main.beancount";
  const child = "activity.beancount";
  const [closesIn, activityIn] = !multi ? [main, main] : roll(2) ? [main, child] : [child, main];
  const repeat = roll(5) === 0;

  const day = 2 + roll(22);
  const date = (offset: number) => `2034-05-${String(day + offset).padStart(2, "0")}`;
  const parent = "Assets:FuzzClose";
  const account = roll(2) ? `${parent}:Shelf` : `${parent}:Room:Shelf`;
  const explicit = `${parent}:Retained`;
  const neighbor = "Assets:FuzzClosed:Neighbor";
  const contra = "Equity:Offset";
  const late = 1 + roll(3);
  const plugin = 'plugin "beancount.plugins.close_tree"';
  const rootLines = repeat ? [plugin, plugin] : [plugin];
  const childLines: string[] = [];
  if (multi) rootLines.push(`include "${child}"`);
  const linesIn = (file: string) => file === main ? rootLines : childLines;
  const closeLines = linesIn(closesIn);
  if (roll(2)) closeLines.push(`${date(-1)} open ${parent}`);
  closeLines.push(`${date(0)} close ${parent}`);

  const activity = linesIn(activityIn);
  for (const opened of [account, explicit, neighbor, contra]) activity.push(`${date(-1)} open ${opened}`);
  activity.push(`${date(late + 1)} close ${explicit}`);
  const post = (offset: number, label: string, target: string) => {
    const units = 1 + roll(30);
    activity.push(`${date(offset)} * "${label}"`, `  ${target}  ${units} EUR`, `  ${contra}  -${units} EUR`, "");
  };
  post(roll(2) ? -1 : 0, "Still active", account);
  post(late, "Explicit close wins", explicit);
  post(late, "Not a descendant", neighbor);
  const line = activity.length + 1;
  post(late, "Closed descendant", account);
  const files = [{ name: main, text: rootLines.join("\n") + "\n" }];
  if (multi) files.push({ name: child, text: childLines.join("\n") + "\n" });
  const tree: BeanTree = {
    name, main, files: multi && roll(2) ? files.toReversed() : files,
    raw: { diagnostics: [`${activityIn}:${line}: Invalid reference to inactive account '${account}'`] },
    findings: [{ code: "account-not-open", file: activityIn, line, details: { account, reason: "closed" } }],
  };
  return { tree, repeated: repeat };
}

async function comparePluginTree(tree: BeanTree, keepDir: string | undefined) {
  const verdict = await compareBeanTree(tree);
  if (keepDir) saveCase(join(keepDir, tree.name), beanCaseFiles(tree), verdict.note);
  if (verdict.status !== "PASS") {
    console.log(`${verdict.status} ${tree.name}  ${verdict.note}\n${JSON.stringify(tree, null, 2)}`);
    if (saveDir) saveCase(join(saveDir, tree.name), beanCaseFiles(tree), verdict.note);
  }
  return verdict;
}

// Keep these cases separate: a booking or plugin error in a general journal can mask the close_tree finding.
async function fuzzCloseTrees(keepDir: string | undefined): Promise<void> {
  const random = rng(seed ^ 0x8de4f3a5);
  const roll = (n: number) => Math.floor(random() * n);
  const results = newCounts();
  let repeats = 0;
  let crossFile = 0;
  for (let i = 0; i < Math.ceil(count / 5); i++) {
    const { tree, repeated } = generatedCloseTree(i, roll);
    if (repeated) repeats++;
    if (tree.files.length > 1) crossFile++;
    countVerdict(results, await comparePluginTree(tree, keepDir));
  }
  console.log(`  close_tree: ${countsLine(results)} (${repeats} written twice, ${crossFile} with closes and descendants in different files)`);
  if (results.FAIL + results.SKIP > 0) process.exitCode = 1;
}

const closingScenarios = [["passing", 1], ["failing", 1], ["disabled", 0], ["failing", 2], ["passing", 2]] as const;

function generatedCheckClosing(i: number, roll: (n: number) => number) {
  const main = "main.beancount";
  const child = "activity.beancount";
  const [outcome, runs] = closingScenarios[i % closingScenarios.length] ?? closingScenarios[0];
  const day = 2 + roll(25);
  const date = (offset: number) => `2035-05-${String(day + offset).padStart(2, "0")}`;
  const amount = 1 + roll(40);
  const account = "Assets:Till";
  const plugin = 'plugin "beancount.plugins.check_closing"\n';
  const closing = roll(2) ? "TRUE" : '"FALSE"';
  // Settle against a different account so the FALSE-marked posting still has a nonzero balance.
  const marked = `${date(0)} * "Marked movement"\n  ${account}  ${amount} EUR\n    closing: ${closing}\n  Equity:Float  -${amount} EUR\n    closing: FALSE\n\n`;
  const settlement = `${date(outcome === "passing" ? 0 : 1)} * "Settle balance"\n  Equity:Transfer  ${amount} EUR\n  ${account}  -${amount} EUR\n`;
  const opens = [account, "Equity:Float", "Equity:Transfer"].map((a) => `${date(-1)} open ${a}\n`).join("");
  const plugins = plugin.repeat(runs) + (runs === 2 ? 'plugin "beancount.plugins.noduplicates"\n' : "");
  const body = multi ? `include "${child}"\n\n` : marked;
  const files = [{ name: main, text: `${plugins}${opens}\n${body}${settlement}` }];
  if (multi) files.push({ name: child, text: (outcome === "disabled" ? plugin : "") + marked });
  const tree: BeanTree = {
    name: `check-closing-${seed}-${i}`, main, files: multi && roll(2) ? files.toReversed() : files,
    raw: { diagnostics: outcome === "failing" ? [
      `<check_closing>:0: Balance failed for '${account}': expected 0 EUR != accumulated ${amount} EUR (${amount} too much)`,
    ] : [] },
    findings: outcome === "failing" ? [{ code: "assertion-failed", file: "<check_closing>", line: 0, details: {
      account, accumulated: String(amount), currency: "EUR", difference: String(amount), expected: "0",
    } }] : [],
  };
  return { tree, outcome, repeated: runs === 2 };
}

async function fuzzCheckClosing(keepDir: string | undefined): Promise<void> {
  const random = rng(seed ^ 0x5ba79923);
  const roll = (n: number) => Math.floor(random() * n);
  const results = newCounts();
  const outcomes = { passing: 0, failing: 0, disabled: 0 };
  let repeats = 0;
  let crossFile = 0;
  for (let i = 0; i < Math.ceil(count / 5); i++) {
    const { tree, outcome, repeated } = generatedCheckClosing(i, roll);
    outcomes[outcome]++;
    if (repeated) repeats++;
    if (tree.files.length > 1) crossFile++;
    countVerdict(results, await comparePluginTree(tree, keepDir));
  }
  const { passing, failing, disabled } = outcomes;
  console.log(`  check_closing: ${countsLine(results)} (${passing} passing, ${failing} failing, ${disabled} disabled controls; ${repeats} repeated, ${crossFile} cross-file)`);
  if (results.FAIL + results.SKIP > 0) process.exitCode = 1;
}

// ───────────── run ─────────────
const dir = mkdtempSync(join(tmpdir(), "ledgermill-fuzz-"));
const raw = newCounts();
const t = tallies();
let valid = 0;
/** `--booking`: the journals bean-check accepts, and of those the model meant to be valid, the ones it rejects (how often it is wrong). */
let accepted = 0;
let rejected = 0;
const bookings = booking ? bookingFuzzer(seed) : null;
/** `--booking`: the journals that only show known differences, and how often each. */
let knownJournals = 0;
const known = new Map<string, number>();
/** `--booking`: the rejected journals whose rows were compared too. */
let rejectedWithRows = 0;
try {
  for (let k = 0; k < count; k++) {
    const files: { name: string; text: string }[] = [];
    let used: string[] = [...COMMODITIES];
    let meantValid = false;
    if (multi) {
      files.push(...multiSet(k));
      used = [...MULTI_COMMODITIES];
    } else {
      const j = numbers ? numbers.journal() : lineJournals ? lineJournals.journal() : bookings ? bookings.journal() : bothWays ? bothWaysJournal() : beancount ? beanJournal() : graph ? graphJournal() : journal();
      files.push({ name: `f${k}.${beancount ? "beancount" : "journal"}`, text: beancount && !bothWays && !booking ? withBeanFileEnds(withRootNames(withLeafOnly(oddDigits(j.text)))) : j.text });
      if ("meantValid" in j) meantValid = j.meantValid;
      if ("second" in j && j.second !== undefined) files.push({ name: `f${k}b.journal`, text: j.second });
      if ("used" in j) used = j.used;
    }
    const paths = files.map((f) => join(dir, f.name));
    for (const [i, f] of files.entries()) writeFileSync(paths[i] as string, f.text);
    const asked = Array.from({ length: 2 }, (_, i): HoldingQuestion => {
      const q = randomQuery(used, rq);
      return { end: i === 0 ? null : q.date, commodity: q.commodity };
    });
    const queries = Array.from({ length: graph ? 2 : 1 + int(2) }, () => randomQuery(used));
    const c: Comparison = await compareAll(paths, false, queries, { holdings: asked });
    if (c.accepted) accepted++;
    else if (c.accepted === false && meantValid && !c.raw.note.startsWith(CRASHED)) rejected++;
    // A long run prints nothing else while it passes.
    if (bookings && k % 25 === 24) console.error(`booking (seed ${seed}): ${k + 1} of ${count}`);
    const differences = bookings ? await knownDifferences(paths[0] as string, c) : null;
    if (differences) {
      knownJournals++;
      for (const d of differences) known.set(d, (known.get(d) ?? 0) + 1);
      continue;
    }
    const v = summarize(c);
    countVerdict(raw, c.raw);
    tally(c, t);
    if (c.raw.status === "PASS" && c.raw.note === "") valid++;
    if (c.raw.note === "both fail, same first error, same lists") rejectedWithRows++;
    const unexpected = v.status === "SKIP" && !EXPECTED_SKIPS.has(skipReason(v.note));
    if (v.status === "FAIL" || unexpected) {
      const queried = c.values.find((x) => x.verdict.status === v.status);
      const shown = multi
        ? files.map((f, i) => `--- ${f.name} (position ${i} in the manifest)\n${f.text}`).join("")
        : `${files[0]?.text}${files[1] ? `--- second file\n${files[1].text}` : ""}`;
      console.log(`${unexpected ? "UNEXPECTED SKIP" : "FAIL"} fuzz#${k} ${v.note}${queried ? `  (--value=${queried.query.date},${queried.query.commodity})` : ""}\n${shown}`);
    }
    if (v.status === "FAIL" || (v.status === "SKIP" && (unexpected || saveSkipped))) {
      if (saveDir) {
        mkdirSync(saveDir, { recursive: true });
        const questions = asked.map((q) => `${q.end ?? "-"},${q.commodity}`).join(" ");
        const name = join(saveDir, `${multi ? "multi" : numbers ? "numbers" : lineJournals ? "lines" : bothWays ? "both" : booking ? "booking" : beancount ? "bean" : graph ? "graph" : "fuzz"}-${seed}-${k}`);
        if (multi) {
          // The manifest order is the order of the indexes; real.ts loads the files as given, so rerun with `real.ts $(ls FILES)`.
          files.forEach((f, i) => writeFileSync(`${name}-${i}.${f.name.split(".").pop()}`, f.text));
          writeFileSync(`${name}.txt`, `${v.note}\nholdings questions (end,commodity): ${questions}\nvalue questions: ${queries.map((q) => `${q.date},${q.commodity}`).join(" ")}\nfiles in manifest order: ${files.map((_, i) => i).join(" ")}\n`);
        } else {
          // Keep the saved journal byte-identical (no prepended comment lines that shift line numbers).
          writeFileSync(`${name}.${beancount ? "beancount" : "journal"}`, files[0]?.text ?? "");
          writeFileSync(`${name}.txt`, `${v.note}\nholdings questions (end,commodity): ${questions}\nvalue questions: ${queries.map((q) => `${q.date},${q.commodity}`).join(" ")}\n`);
          if (files[1]) writeFileSync(`${name}.second.journal`, files[1].text);
        }
      }
    }
  }
} finally {
  if (!keep) rmSync(dir, { recursive: true, force: true });
  else console.log(`journals kept in ${dir}`);
}
const counts = countsLine;
console.log(`fuzz${graph ? " --graph" : ""}${numbers ? " --numbers" : ""}${lineJournals ? " --lines" : ""}${multi ? " --multi" : bothWays ? " --both-ways" : booking ? " --booking" : beancount ? " --beancount" : ""} (seed ${seed}): raw ${raw.PASS} pass (${valid} valid, the rest fail in both), ${countsLine(raw).replace(/^\d+ pass, /, "")}`);
if (bookings) console.log(`${bookings.summary()}\n  accepted by bean-check: ${accepted} of ${count}; meant to be valid but rejected: ${rejected}; rejected journals with the same rows too: ${rejectedWithRows}`);
if (bookings) console.log(`  known differences, counted apart (${knownJournals} journals): ${[...known].sort(([a], [b]) => a.localeCompare(b)).map(([k, n]) => `${k} ${n}`).join("; ") || "none"}`);
if ((beancount && !bothWays && !booking) || multi) {
  const p = pluginRuns;
  console.log(
    `  plugins: implicit_prices on in ${p.implicitPrices} of ${p.journals} Beancount journals (${p.implicitPricesTwice} written twice), auto_accounts on in ${p.autoAccounts} (${p.opensDropped} with some opens dropped, ${p.allOpensDropped} with all), noduplicates on in ${p.noDuplicates} (${p.noDuplicatesTwice} written twice), ${p.copies} entries written again (${p.copiesFromAnotherFile} copied from the previous file), sellgains on in ${p.sellGains} (${p.sellGainsTwice} written twice) with ${p.sales.exact + p.sales.within + p.sales.beyond + p.sales.rest} sales at a cost and a price: ${p.sales.exact} exact, ${p.sales.within} off within the limit, ${p.sales.beyond} off beyond it, ${p.sales.rest} a total price that does not divide, check_commodity on in ${p.checkCommodity} (${p.checkCommodityTwice} written twice, ${p.checkCommodityOwnUndeclared} with a currency of their own left undeclared, before copies) among ${p.commodityDirectives} commodity directives, unique_prices on in ${p.uniquePrices} (${p.uniquePricesTwice} written twice, ${p.uniquePricesWithGroups} with same-day price groups, ${p.uniquePricesAfterImplicit} after an implicit_prices line, ${p.uniquePricesBeforeImplicit} before one) among ${p.groups} same-day price groups (${p.groupsDisagreeing} with two rates, ${p.groupsScaleOnly} one rate at other places, ${p.groupsAtImplicit} on the day and pair of an annotation or a cost, of which ${p.groupsAtImplicitDiffering} with another rate, ${p.groupsOnPreviousFile} on a pair of the previous file)`,
  );
  console.log(`  leafonly: ${p.leafOnly} enabled (${p.leafOnlyTwice} written twice, ${p.leafOnlyWithIncludes} roots with other Beancount files)`);
  const m = marginRuns;
  console.log(
    `  margin comments: on the first line of ${m.first} of ${m.files} Beancount files, on the last line with a newline of ${m.lastEnded}, on the last line without one of ${m.lastOpen} (${m.crlf} of the files with a comment have CRLF line ends)`,
  );
}
if (multi) {
  const m = t.multi;
  console.log(`  postings: ${counts(m.postings)}\n  prices: ${counts(m.prices)}\n  --cost: ${counts(m.cost)}\n  --value: ${counts(m.value)}\n  holdings: ${counts(m.holdings)}`);
} else if (beancount) {
  const b = t.beancount;
  console.log(`  format: ${beanFormatLine(t)}\n  prices: ${counts(b.prices)}\n  cost: ${counts(b.cost)}\n  value: ${counts(b.value)}\n  holdings: ${counts(b.holdings)}`);
} else {
  console.log(`  postings: ${counts(t.postings)}\n  prices: ${counts(t.prices)}\n  format: ${formatLine(t)}\n  --cost: ${counts(t.cost)}\n  --value: ${counts(t.value)}\n  holdings: ${counts(t.holdings)}`);
}
const b = t.beancount;
const m = t.multi;
const unexpected = unexpectedSkips(raw, t.format, t.beanFormat.format, t.cost, t.value, t.postings, t.prices, t.holdings, b.cost, b.value, b.prices, b.holdings, m.postings, m.prices, m.cost, m.value, m.holdings);
for (const [k, n] of Object.entries(unexpected)) console.log(`UNEXPECTED SKIP ${k} (${n}): a refusal not in EXPECTED_SKIPS (lib.ts)`);
const failures = raw.FAIL + t.format.FAIL + t.beanFormat.format.FAIL + t.cost.FAIL + t.value.FAIL + t.postings.FAIL + t.prices.FAIL + t.holdings.FAIL + b.cost.FAIL + b.value.FAIL + b.prices.FAIL + b.holdings.FAIL;
if (failures + m.postings.FAIL + m.prices.FAIL + m.cost.FAIL + m.value.FAIL + m.holdings.FAIL > 0 || Object.keys(unexpected).length > 0) process.exitCode = 1;
// Include trees come after all the sets, from their own generator, so that the sets a seed gives stay the same.
if (multi) {
  const questions = (rand: () => number) => ({
    queries: Array.from({ length: 1 + Math.floor(rand() * 2) }, () => randomQuery(MULTI_COMMODITIES, rand)),
    holdings: [null, randomQuery(MULTI_COMMODITIES, rand).date].map((end) => ({ end, commodity: randomQuery(MULTI_COMMODITIES, rand).commodity })),
  });
  await fuzzTrees({ count, seed, saveDir, keep, saveSkipped, beancount: beanFiles, questions: () => questions(r) });
  await fuzzBeanTrees(count, seed, keep ? dir : undefined, saveDir ?? undefined);
  await fuzzMixedTrees({ count, seed, saveDir, keep, saveSkipped, questions });
  await fuzzRepeats(count * 5, seed, saveDir);
}
if (multi || (beancount && !bothWays && !booking)) {
  await fuzzCloseTrees(keep ? dir : undefined);
  await fuzzCheckClosing(keep ? dir : undefined);
}
