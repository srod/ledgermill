// The differences from the reference that `fuzz.ts --booking` knows and counts apart, each with a ticket of its own. A journal is
// counted only when, with the difference allowed for, everything else still agrees: the first error, and the rows where the raw
// comparison would compare them. Anything more in the same journal keeps it a FAIL.
import { readFileSync } from "node:fs";
import { basename } from "node:path";
import {
  ALL_HIDDEN,
  type Comparison,
  CRASHED,
  firstDiff,
  type FlatPosting,
  hiddenDifference,
  listsComparable,
  loadedBeancount,
  numbersByValue,
  queryBeancount,
  runBeancountTool,
  withBasenames,
} from "./lib.ts";

const PRICE_CURRENCY = "a price in another currency than the cost: accepted";
/**
 * The reference books the currency groups one after the other, and reports no units at a cost for one it booked, also beside the error
 * of another group, which drops the transaction. ledgermill reports only that error.
 */
const ZERO_BESIDE_AN_ERROR = "no units at a cost, beside the error of another currency group";
/** The errors which drop a transaction, as the reference words them and as ledgermill's `details.reason` names them. */
const DROPPING: readonly (readonly [string, string])[] = [
  ["Not enough lots", "not-enough-lots"],
  ["No position matches", "no-matching-lot"],
  ["Ambiguous matches", "ambiguous-lot-match"],
  ["Too many missing numbers", "too-many-missing-numbers"],
  ["Failed to categorize", "cannot-infer-currency"],
  ["Cost is negative", "negative-cost"],
];
/** A posting with a cost and no units, written as zero or left out (which may round to zero). */
const NO_UNITS_AT_A_COST = /^\s+\S+\s+(-?0(\.0+)?\s+)?([A-Z]+\s+)?\{/;
/** A traceback: there is no answer to compare with, whatever ledgermill says. */
const CRASH = "the reference crashed";

type Line = { line: number; message: string };

/** The line of the header of the transaction that `line` is in. */
const header = (lines: string[], line: number) => {
  let k = line;
  while (k > 0 && !/^\d/.test(lines[k - 1] ?? "")) k--;
  return k;
};

const withoutFile = (rows: FlatPosting[]) => rows.map((r) => ({ ...r, file: "" }));

/**
 * The known differences that account for all of what the comparison of the journal at `path` found, or null when it found nothing or
 * anything else.
 */
export async function knownDifferences(path: string, c: Comparison): Promise<string[] | null> {
  if (c.formatCheck && c.formatCheck.verdict.status !== "PASS") return null;
  const text = readFileSync(path, "utf8");
  // Failures that the first error and the rows checked below would not show.
  if (c.raw.status !== "FAIL" || ["answers differ", "wasm threw", ALL_HIDDEN].some((note) => c.raw.note.startsWith(note))) return null;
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
    return [e];
  });
  const [mine] = errors;
  if (theirs[0] && mine && theirs[0].line !== mine.line) {
    const zero = (e: Line) =>
      e.message.startsWith("Amount is zero") && NO_UNITS_AT_A_COST.test(lines[e.line - 1] ?? "") && header(lines, e.line) === header(lines, mine.line);
    const rest = theirs.filter((e) => !zero(e));
    const reason = DROPPING.find(([message]) => rest[0]?.message.startsWith(message))?.[1];
    if (rest.length < theirs.length && reason !== undefined && mine.details.reason === reason) {
      if (await hiddenDifference(path, errors, ours.transactions.length)) return null;
      used.add(ZERO_BESIDE_AN_ERROR);
      theirs = rest;
    }
  }
  if (theirs[0]?.line !== mine?.line) return null;

  if (listsComparable(errors)) {
    // Numbers by value throughout, as the whole mode compares them.
    const ref = numbersByValue(await queryBeancount(path));
    const mine = numbersByValue({ transactions: ours.transactions, postings: ours.postings });
    if (firstDiff(withBasenames(ref.transactions), withBasenames(mine.transactions)) !== null) return null;
    if (firstDiff(withoutFile(ref.postings), withoutFile(mine.postings)) !== null) return null;
  }
  return used.size > 0 ? [...used] : null;
}
