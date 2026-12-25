// The differences from the reference that `fuzz.ts --booking` knows and counts apart, each with a ticket of its own. A journal is
// counted only when, with the difference allowed for, the first error still agrees. Anything more that the comparison would see in the
// same journal keeps it a FAIL.
import { readFileSync } from "node:fs";
import { basename } from "node:path";
import { ALL_HIDDEN, type Comparison, CRASHED, hiddenDifference, loadedBeancount, runBeancountTool } from "./lib.ts";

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

/**
 * The known differences that account for all of what the comparison of the journal at `path` found, or null when it found nothing or
 * anything else.
 */
export async function knownDifferences(path: string, c: Comparison): Promise<string[] | null> {
  if (c.formatCheck && c.formatCheck.verdict.status !== "PASS") return null;
  const text = readFileSync(path, "utf8");
  // Failures that the first error checked below would not show.
  if (c.raw.status !== "FAIL" || ["answers differ", "wasm threw", ALL_HIDDEN].some((note) => c.raw.note.startsWith(note))) return null;
  if (c.raw.note.startsWith(CRASHED)) return [CRASH];

  const lines = text.split("\n");
  const check = await runBeancountTool("bean-check", [path]);
  const theirs: Line[] = `${check.stdout}${check.stderr}`.split("\n").flatMap((l) => {
    const m = /^\S.*?:(\d+): (.*)/.exec(l);
    return m ? [{ line: Number(m[1]), message: m[2] as string }] : [];
  });
  const ours = loadedBeancount(basename(path), text);
  const errors = ours.findings.filter((f) => f.severity === "error");

  const [mine] = errors;
  if (!theirs[0] || !mine || theirs[0].line === mine.line) return null;
  const zero = (e: Line) =>
    e.message.startsWith("Amount is zero") && NO_UNITS_AT_A_COST.test(lines[e.line - 1] ?? "") && header(lines, e.line) === header(lines, mine.line);
  const rest = theirs.filter((e) => !zero(e));
  const reason = DROPPING.find(([message]) => rest[0]?.message.startsWith(message))?.[1];
  if (rest.length === theirs.length || reason === undefined || mine.details.reason !== reason || rest[0]?.line !== mine.line) return null;
  return (await hiddenDifference(path, errors, ours.transactions.length)) ? null : [ZERO_BESIDE_AN_ERROR];
}
