// The differences from the reference that `fuzz.ts --booking` knows and counts apart, each with a ticket of its own. A journal is
// counted only when, with the difference allowed for, everything else still agrees: the first error, and the rows where the raw
// comparison would compare them. Anything more in the same journal keeps it a FAIL.
import { readFileSync } from "node:fs";
import { basename } from "node:path";
import {
  type Comparison,
  CRASHED,
  firstDiff,
  type FlatPosting,
  listsComparable,
  loadedBeancount,
  numbersByValue,
  queryBeancount,
  runBeancountTool,
  withBasenames,
} from "./lib.ts";

const PRICE_CURRENCY = "a price in another currency than the cost: accepted";
/** A traceback: there is no answer to compare with, whatever ledgermill says. */
const CRASH = "the reference crashed";

type Line = { line: number; message: string };

const byLine = (rows: FlatPosting[]) =>
  rows
    .map((r) => ({ ...r, file: "" }))
    .sort((a, b) => a.date.localeCompare(b.date) || a.line - b.line || a.currency.localeCompare(b.currency));

/**
 * The known differences that account for all of what the comparison of the journal at `path` found, or null when it found nothing or
 * anything else.
 */
export async function knownDifferences(path: string, c: Comparison): Promise<string[] | null> {
  if (c.formatCheck && c.formatCheck.verdict.status !== "PASS") return null;
  const text = readFileSync(path, "utf8");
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
    return [e];
  });
  if (theirs[0]?.line !== errors[0]?.line) return null;

  if (listsComparable(errors)) {
    // Numbers by value throughout, as the whole mode compares them.
    const ref = numbersByValue(await queryBeancount(path));
    const mine = numbersByValue({ transactions: ours.transactions, postings: ours.postings });
    if (firstDiff(withBasenames(ref.transactions), withBasenames(mine.transactions)) !== null) return null;
    const [x, y] = [byLine(ref.postings), byLine(mine.postings)];
    if (firstDiff(x, y) !== null) return null;
  }
  return used.size > 0 ? [...used] : null;
}
