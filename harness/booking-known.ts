// The differences from the reference that `fuzz.ts --booking` knows and counts apart, each with a ticket of its own. A journal is
// counted only when, with the difference allowed for, everything else still agrees: the first error, and the rows where the raw
// comparison would compare them. Anything more in the same journal keeps it a FAIL.
import { readFileSync } from "node:fs";
import { basename } from "node:path";
import {
  canonicalNumber,
  type Comparison,
  CRASHED,
  firstDiff,
  type FlatPosting,
  listsComparable,
  loadedBeancount,
  numbersByValue,
  queryBeancount,
  runBeancountTool,
  type Transaction,
  withBasenames,
} from "./lib.ts";

const PRICE_CURRENCY = "a price in another currency than the cost: accepted";
const CATEGORIZE_LINE = "a categorisation error on the transaction's line, not the posting's";
const GROUP_ORDER = "currency groups in another order next to a cost worked out";
const NONE_OPEN_COST = "inferred-cost: a cost without a number under NONE";
const SEVERAL_OPEN_COSTS = "inferred-cost: several costs without a number";

/** A lot bought and sold out in one transaction stays behind as a lot of no units, which a later sale lists as `0`. */
const ZERO_ROW = "a row of zero units for a lot bought and sold out in one transaction";
/** A traceback: there is no answer to compare with, whatever ledgermill says. */
const CRASH = "the reference crashed";

type Line = { line: number; message: string };

/** A cost spec that names no number: `{}`, `{EUR}`, a date or a label. */
const openCost = (posting: string) => /\{(?!\s*-?\d+\.\d)[^}]*\}/.test(posting);
/** A cost spec that leaves the currency to work out: an open cost, or a number alone. */
const noCurrency = (posting: string) => openCost(posting) || /\{(?![^}]*\b(EUR|USD)\b)[^}]*\}/.test(posting);
const header = (lines: string[], line: number) => {
  let at = line;
  while (at > 1 && (lines[at - 1] ?? "").startsWith(" ")) at--;
  return at;
};

/** The rows of a transaction grouped by the currency they balance in, keeping their order: null when a group is not in one run. */
function groups(rows: Transaction["postings"]): Map<string, string> | null {
  const out = new Map<string, string[]>();
  let last = "";
  for (const p of rows) {
    const a = p.amounts[0];
    const group = a?.lot?.cost?.commodity ?? a?.cost?.amount.commodity ?? a?.commodity ?? "";
    if (group !== last && out.has(group)) return null;
    out.set(group, [...(out.get(group) ?? []), JSON.stringify(p)]);
    last = group;
  }
  return new Map([...out].map(([g, r]) => [g, r.join("\n")]));
}

/** Whether two transactions differ only in the order of their currency groups. */
function sameButGroupOrder(theirs: Transaction, ours: Transaction): boolean {
  const [a, b] = [groups(theirs.postings), groups(ours.postings)];
  if (!a || !b || a.size !== b.size) return false;
  return firstDiff({ ...theirs, postings: [] }, { ...ours, postings: [] }) === null && [...a].every(([g, rows]) => b.get(g) === rows);
}

const byLine = (rows: FlatPosting[]) =>
  rows
    .map((r) => ({ ...r, file: "" }))
    .sort((a, b) => a.date.localeCompare(b.date) || a.line - b.line || a.currency.localeCompare(b.currency));

const isZero = (quantity: string) => canonicalNumber(quantity) === "0";

/**
 * Our lists without the rows of zero units of a lot (account, commodity and cost) that an earlier transaction bought and sold the
 * same number of. Any other row of zero units stays.
 */
function withoutZeroRows(transactions: Transaction[], postings: FlatPosting[]) {
  const soldOut = new Set<string>();
  const dropped = new Set<string>();
  const kept = transactions.map((t) => {
    const inThis = new Set<string>();
    const rows = t.postings.filter((p) => {
      const a = p.amounts[0];
      if (!a?.lot?.cost) return true;
      const lot = `${p.account} ${a.commodity} ${canonicalNumber(a.lot.cost.quantity)} ${a.lot.cost.commodity}`;
      const quantity = canonicalNumber(a.quantity);
      if (quantity === "0") {
        if (!soldOut.has(lot)) return true;
        dropped.add(`${p.line} ${a.commodity}`);
        return false;
      }
      inThis.add(`${lot}|${quantity}`);
      return true;
    });
    // Added after the rows: a lot is only left behind for a later transaction.
    for (const entry of inThis) {
      const [lot = "", quantity = ""] = entry.split("|");
      if (inThis.has(`${lot}|-${quantity}`)) soldOut.add(lot);
    }
    return { ...t, postings: rows };
  });
  const flat = postings.filter((r) => !(isZero(r.number) && dropped.has(`${r.line} ${r.currency}`)));
  return { transactions: kept, postings: flat, any: dropped.size > 0 };
}

/** Why `inferred-cost` refuses the journal, when it is one of the two known shapes. */
function refusedCause(name: string, text: string): string | null {
  const blocks = text.split("\n\n");
  for (let n = 1; n <= blocks.length; n++) {
    const prefix = `${blocks.slice(0, n).join("\n\n")}\n`;
    if (!loadedBeancount(name, prefix).findings.some((f) => f.code === "unsupported-syntax")) continue;
    const open = (blocks[n - 1] ?? "").split("\n").filter(openCost);
    const method = (account: string) =>
      new RegExp(`open ${account} "(\\w+)"`).exec(text)?.[1] ?? /"booking_method" "(\w+)"/.exec(text)?.[1] ?? "STRICT";
    if (open.some((p) => method(p.trim().split(/\s+/)[0] ?? "") === "NONE")) return NONE_OPEN_COST;
    return open.length > 1 ? SEVERAL_OPEN_COSTS : null;
  }
  return null;
}

/**
 * The known differences that account for all of what the comparison of the journal at `path` found, or null when it found nothing or
 * anything else.
 */
export async function knownDifferences(path: string, c: Comparison): Promise<string[] | null> {
  if (c.formatCheck && c.formatCheck.verdict.status !== "PASS") return null;
  const text = readFileSync(path, "utf8");
  if (c.raw.status === "SKIP") {
    const cause = c.raw.note === "unsupported: inferred-cost" ? refusedCause(basename(path), text) : null;
    return cause ? [cause] : null;
  }
  if (c.raw.status !== "FAIL" || c.raw.note.startsWith("answers differ") || c.raw.note.startsWith("wasm threw")) return null;
  if (c.raw.note.startsWith(CRASHED)) return [CRASH];

  const lines = text.split("\n");
  const check = await runBeancountTool("bean-check", [path]);
  let theirs: Line[] = `${check.stdout}${check.stderr}`.split("\n").flatMap((l) => {
    const m = /^\S.*?:(\d+): (.*)/.exec(l);
    return m ? [{ line: Number(m[1]), message: m[2] as string }] : [];
  });
  const ours = loadedBeancount(basename(path), text);
  const errors = ours.findings.filter((f) => f.severity === "error");
  const used = new Set<string>();

  theirs = theirs.flatMap((e) => {
    const posting = lines[e.line - 1] ?? "";
    const cost = /\{[^}]*\b(EUR|USD)\b/.exec(posting)?.[1];
    const price = /@ -?[\d.]+ (EUR|USD)/.exec(posting)?.[1];
    if (e.message.startsWith("Cost and price currencies must match") && cost && price && cost !== price) {
      used.add(PRICE_CURRENCY);
      return [];
    }
    const at = header(lines, e.line);
    const moved = errors.some((f) => f.line === at && ["cannot-infer-anything", "several-cost-currencies-match"].includes(f.details.reason ?? ""));
    if (e.message.startsWith("Failed to categorize posting") && at !== e.line && moved) {
      used.add(CATEGORIZE_LINE);
      return [{ ...e, line: at }];
    }
    return [e];
  });
  // The reference orders its errors by line, so a moved one stays in place among those of other transactions.
  if (theirs[0]?.line !== errors[0]?.line) return null;

  if (listsComparable(errors)) {
    // Numbers by value throughout, as the whole mode compares them.
    const ref = numbersByValue(await queryBeancount(path));
    const mine = numbersByValue(withoutZeroRows(ours.transactions, ours.postings));
    if (mine.any) used.add(ZERO_ROW);
    const [a, b] = [withBasenames(ref.transactions), withBasenames(mine.transactions)];
    if (a.length !== b.length) return null;
    for (const [i, t] of a.entries()) {
      const o = b[i] as Transaction;
      if (firstDiff(t, o) === null) continue;
      const body = lines.slice(t.source.line, t.source.line + 12);
      const end = body.findIndex((l) => !l.startsWith(" "));
      if (!body.slice(0, end < 0 ? body.length : end).some(noCurrency) || !sameButGroupOrder(t, o)) return null;
      used.add(GROUP_ORDER);
    }
    const [x, y] = [byLine(ref.postings), byLine(mine.postings)];
    if (firstDiff(x, y) !== null) return null;
  }
  return used.size > 0 ? [...used] : null;
}
