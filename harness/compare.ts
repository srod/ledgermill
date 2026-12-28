// bun harness/compare.ts [--quiet] [--only TEXT]
// Runs hledger (or bean-check and bean-query, for .beancount files) and our wasm on every corpus journal
// and multi-file pair and diffs typed values.
import { readdirSync } from "node:fs";
import { basename, join } from "node:path";
import { runBeanIncludeCases } from "./bean-include-cases.ts";
import { childrenFirst, parityTrees, runDifferences, writeCase } from "./includes.ts";
import { runCases } from "./lib.ts";

const ROOT = join(import.meta.dir, "..");
const PROTOTYPE = join(import.meta.dir, "journals/prototype");
const APP = join(import.meta.dir, "journals/app");
const SPEC = join(ROOT, "spec/hledger/probes");
const DIRS = [
  ["prototype", PROTOTYPE, ".journal"],
  ["app", APP, ".journal"],
  ["spec", SPEC, ".journal"],
  ["app", APP, ".beancount"],
  ["spec-beancount", join(ROOT, "spec/beancount/probes"), ".beancount"],
] as const;

// Files loaded together, in this order (names without `.journal`).
const pairs: [string, string][] = [
  ["p4b", "p4a"],
  ["x6a", "x6b"],
  ["x6b", "x6a"],
  ["cd1", "cd2"],
  ["dd1", "dd2"],
  ["dm1", "dm2"],
  ["da", "db"],
  ["f1", "f2"],
  ["u9a", "u9b"],
  ["m1a", "m1b"],
  ["m2a", "m1b"],
  ["m3a", "m3b"],
  ["h1", "h2"],
  ["h3", "h4"],
  ["h5", "h6"],
  ["y8a", "y8b"],
  ["g1", "g2"],
  ["x13", "x13b"],
  ["val-f1", "val-f2"],
  ["val-f2", "val-f1"],
  ["val-f3", "val-f4"],
  ["val-f4", "val-f3"],
  ["val-f5", "val-f6"],
  ["val-f6", "val-f5"],
  ["val-ty9a", "val-ty9b"],
  ["val-ty9b", "val-ty9a"],
];
const fixturePairs: [string, string][] = [
  ["sibling-alias-scope", "sibling-alias-isolation"],
  ["sibling-d-presentation", "sibling-d-no-directive"],
];

// Journals where hledger adds the sub-accounts of an account in an order that follows no rule we
// know (spec/hledger/assignments.md): the values agree, the places of a sum can differ.
const placesMayDiffer = new Set(["assign-inclusive-order-names-x123.journal"]);

// Probes ledgermill refuses whole, which are only format()-checked like the ones in probes/refused: the 28- and 32-place rates of
// unique-prices-places make it refuse the journal (`number-too-large`, spec/beancount/unique-prices.md); unique-prices-places-short is compared instead.
// booking-units-left-out-undated is accepted by both, but the reference gives its lots no date and ledgermill the transaction's
// (spec/beancount/lots-and-booking.md); booking-units-left-out writes the dates and is compared.
const refusedWhole = new Set(["unique-prices-places.beancount", "booking-units-left-out-undated.beancount"]);

// Pairs of spec probes (spec/hledger/assertion-order.md, assertion-failures.md,
// assignment-processing.md): each file has its own running balances, and the first file with an
// error has the first error.
const specPairs: [string, string][] = [
  ["assert-file-a", "assert-file-b"],
  ["assert-file-b", "assert-file-a"],
  ["assert-file-a", "assert-file-c"],
  ["assert-file-c", "assert-file-c"],
  ["assert-file-late-fail", "assert-file-early-fail"],
  ["assert-file-early-fail", "assert-file-late-fail"],
  ["assert-file-late-fail", "assert-file-parse-error"],
  ["assert-file-parse-error", "assert-file-late-fail"],
  ["assert-file-late-fail", "assert-file-unbalanced"],
  ["assert-file-unbalanced", "assert-file-late-fail"],
  ["assert-file-a", "assign-file-b"],
  // Rules (spec/hledger/rules-ignored.md): a file is read to its end before the next starts.
  ["rule-file-a", "rule-file-b"],
  ["rule-file-b", "rule-file-a"],
  ["rule-file-c", "rule-file-a"],
];

// Sets of several files (spec/beancount/several-files.md): all the Beancount files together are one ledger, all the hledger files
// together are one. Files are loaded in the order listed; the reference runs per ledger, the Beancount one through a root that includes the
// files, and the results are merged (harness/README.md, "Several ledgers").
// `a` and `b` are valid together: `b` opens only what `a` does not.
const SEVERAL = join(ROOT, "spec/beancount/probes/several-files");
const severalSets: string[][] = [
  // Two or three ledgers with an account, a commodity, a price and a day in common, in every position of the hledger file.
  ["a.beancount", "b.beancount"],
  ["b.beancount", "a.beancount"],
  ["a.beancount", "b.beancount", "c.journal"],
  ["b.beancount", "a.beancount", "c.journal"],
  ["c.journal", "a.beancount", "b.beancount"],
  ["c.journal", "b.beancount", "a.beancount"],
  ["a.beancount", "c.journal", "b.beancount"],
  ["b.beancount", "c.journal", "a.beancount"],
  ["a.beancount", "c.journal"],
  ["c.journal", "a.beancount"],
  // Hledger files with a Beancount file between them are still one ledger: the shared day goes c, a, d (and P lines of both).
  ["c.journal", "a.beancount", "d.journal"],
  ["d.journal", "b.beancount", "c.journal", "a.beancount"],
  ["a.beancount", "c.journal", "b.beancount", "d.journal"],
  ["d.journal", "c.journal", "a.beancount"],
  // Both files open the same accounts: a duplicate open in the second file.
  ["open-a.beancount", "open-b.beancount"],
  ["open-b.beancount", "open-a.beancount"],
  ["open-a.beancount", "open-b.beancount", "c.journal"],
  // The walk goes by date and line before the file: the open on line 5 is the duplicate, whichever file is first.
  ["order-open-a.beancount", "order-open-b.beancount"],
  ["order-open-b.beancount", "order-open-a.beancount"],
  // A balance in the second file adds up the postings of both; a pad in one file is filled by a balance in the other.
  ["bal-a.beancount", "bal-b.beancount"],
  ["bal-b.beancount", "bal-a.beancount"],
  ["bal-a.beancount", "c.journal", "bal-b.beancount"],
  ["bal-a.beancount", "bal-wrong-b.beancount"],
  ["pad-a.beancount", "pad-b.beancount"],
  ["pad-b.beancount", "pad-a.beancount"],
  ["pad-a.beancount", "c.journal", "pad-b.beancount"],
  // The reference adds the postings of a day by line, not by file, and its sums round at each step (holdings).
  ["sum-order-a.beancount", "sum-order-b.beancount"],
  ["sum-order-b.beancount", "sum-order-a.beancount"],
  // The options and plugins of the first file (the root) serve all, those of the others are ignored (spec/beancount/several-files.md).
  ["fifo-a.beancount", "sale-b.beancount"],
  ["sale-b.beancount", "fifo-a.beancount"],
  ["auto-a.beancount", "auto-b.beancount"],
  ["auto-b.beancount", "auto-a.beancount"],
  ["implicit-a.beancount", "implicit-b.beancount"],
  ["implicit-b.beancount", "implicit-a.beancount"],
  ["implicit-a.beancount", "c.journal", "implicit-b.beancount"],
  // noduplicates: the root's plugin line makes the check run over every file, a copy in another file is blamed on the
  // later of the two in the walk, and with the line only in the second file nothing runs (spec/beancount/noduplicates.md).
  ["noduplicates-a.beancount", "noduplicates-b.beancount"],
  ["noduplicates-b.beancount", "noduplicates-a.beancount"],
  ["noduplicates-a.beancount", "c.journal", "noduplicates-b.beancount"],
  // The same date and line in two files: the file loaded later is blamed, in either order.
  ["noduplicates-same-line-1.beancount", "noduplicates-same-line-2.beancount"],
  ["noduplicates-same-line-2.beancount", "noduplicates-same-line-1.beancount"],
  // sellgains: the root's line checks the sales of every file, each error on its own file and line, the walk goes by date and then line
  // (the sale of c comes before the one of a), and with the line only in the second file nothing runs (spec/beancount/sellgains.md).
  ["sellgains-a.beancount", "sellgains-b.beancount"],
  ["sellgains-b.beancount", "sellgains-a.beancount"],
  ["sellgains-a.beancount", "sellgains-c.beancount", "sellgains-b.beancount"],
  ["sellgains-c.beancount", "sellgains-a.beancount", "sellgains-b.beancount"],
  ["sellgains-a.beancount", "c.journal", "sellgains-b.beancount"],
  // check_commodity: the root's line checks the uses of every file and a commodity directive in any file declares (the account named is the
  // smallest of all the files), a line in an included file runs nothing, and with the line only in an included file (root b) nothing is
  // reported (spec/beancount/check-commodity.md).
  ["check-commodity-a.beancount", "check-commodity-b.beancount", "check-commodity-c.beancount"],
  ["check-commodity-b.beancount", "check-commodity-c.beancount", "check-commodity-a.beancount"],
  ["check-commodity-a.beancount", "check-commodity-b.beancount"],
  ["check-commodity-a.beancount", "c.journal", "check-commodity-b.beancount"],
  // unique_prices: the root's line compares the price entries of every file (the error can point into an included file, and on a line two
  // files share the walk puts the file loaded first before the other), a line in an included file runs nothing, and with the line only in an
  // included file (root b, root d) nothing is reported (spec/beancount/unique-prices.md).
  ["unique-prices-a.beancount", "unique-prices-b.beancount", "unique-prices-c.beancount"],
  ["unique-prices-b.beancount", "unique-prices-a.beancount"],
  ["unique-prices-a.beancount", "unique-prices-d.beancount"],
  ["unique-prices-d.beancount", "unique-prices-a.beancount"],
  ["unique-prices-a.beancount", "c.journal", "unique-prices-b.beancount"],
  // Renamed roots: each file is read with its own names and the ledger's are the root's (spec/beancount/root-names.md).
  ["root-actifs.beancount", "uses-assets.beancount"],
  ["uses-assets.beancount", "root-actifs.beancount"],
  ["root-actifs.beancount", "renames-biens.beancount"],
  ["renames-biens.beancount", "root-actifs.beancount"],
  ["root-plain.beancount", "renames-biens.beancount"],
  ["root-actifs.beancount", "uses-actifs.beancount"],
  ["root-plain.beancount", "uses-actifs.beancount"],
  ["root-actifs.beancount", "uses-assets.beancount", "c.journal"],
  // A ledger the reference rejects: the first error is that of the file first in the manifest.
  ["unbalanced.beancount", "unbalanced.journal"],
  ["unbalanced.journal", "unbalanced.beancount"],
  ["unbalanced.journal", "unbalanced-2.journal", "unbalanced.beancount"],
  ["unbalanced.beancount", "unbalanced.journal", "unbalanced-2.journal"],
  ["unbalanced-2.journal", "unbalanced.beancount", "unbalanced.journal"],
  ["unbalanced.beancount", "a.beancount"],
  ["a.beancount", "unbalanced.beancount", "b.beancount"],
  ["a.beancount", "unbalanced.journal"],
  ["unbalanced.journal", "a.beancount", "c.journal"],
  // A file ledgermill refuses next to good ones: the Beancount ledger is refused, so the set is a SKIP.
  ["refused.beancount", "a.beancount"],
  ["a.beancount", "c.journal", "refused.beancount"],
].map((files) => files.map((f) => join(SEVERAL, f)));
// Plainledger's own Beancount journals with each other and with its hledger ones (they share Assets:Bank and the like, so rows are added).
const appSets: string[][] = [
  ["proj002-price-unit.beancount", "verbatim-price-annotations.beancount"],
  ["beancount-lot-matrix.beancount", "generated-padding.beancount", "proj008-payee-narration.beancount"],
  ["valuation-dates.beancount", "valuation-fifo-components.beancount", "valuation-costs.beancount"],
  ["valuation-precedence.beancount", "valuation-graph.beancount", "valuation-dates.beancount"],
  ["proj007-flagged-unicode.beancount", "zero-posting.beancount", "proj002-price-unit.beancount"],
  ["valuation-costs.beancount", "valuation-costs.journal"],
  ["valuation-dates.journal", "valuation-dates.beancount"],
  ["valuation-graph.beancount", "valuation-graph.journal"],
  ["valuation-precedence.beancount", "valuation-precedence.journal", "beancount-lot-matrix.beancount"],
  ["proj002-price-unit.beancount", "proj002-price-unit.journal", "verbatim-price-annotations.beancount"],
  ["proj002-price-unit.journal", "proj004-balance-assertion.journal", "proj002-price-unit.beancount"],
  ["valuation-dates.journal", "valuation-costs.beancount", "valuation-precedence.journal", "valuation-dates.beancount"],
  // The app's crypto demo: the same 118 transactions in both syntaxes, so every account, commodity and price is shared.
  ["crypto-demo.journal", "crypto-demo.beancount"],
].map((files) => files.map((f) => join(APP, f)));
// Every Beancount journal of the app together, with three of its hledger ones in the middle.
const appBeancount = readdirSync(APP).filter((f) => f.endsWith(".beancount")).sort().map((f) => join(APP, f));
const appEverything = [...appBeancount.slice(0, 6), join(APP, "valuation-dates.journal"), join(APP, "proj002-price-unit.journal"), join(APP, "valuation-graph.journal"), ...appBeancount.slice(6)];

// The journals of `app` are Plainledger's own test journals: its holdings reads are compared on them too.
const cases: { name: string; paths: string[]; ignorePlaces?: boolean; plainledger?: boolean; formatOnly?: boolean }[] = [];
for (const [label, dir, extension] of DIRS)
  for (const f of readdirSync(dir).filter((f) => f.endsWith(extension)).sort())
    cases.push({
      name: `${label}/${f}`,
      paths: [join(dir, f)],
      ...(placesMayDiffer.has(f) ? { ignorePlaces: true } : {}),
      ...(refusedWhole.has(f) ? { formatOnly: true } : {}),
      ...(dir === APP ? { plainledger: true } : {}),
    });
// The Beancount probes ledgermill refuses or cannot parse are not compared (see the README), but format() must leave them alone
// or still align them like bean-format.
const REFUSED = join(ROOT, "spec/beancount/probes/refused");
for (const f of readdirSync(REFUSED).filter((f) => f.endsWith(".beancount")).sort())
  cases.push({ name: `refused-beancount/${f}`, paths: [join(REFUSED, f)], formatOnly: true });
for (const [dir, list] of [[PROTOTYPE, pairs], [APP, fixturePairs], [SPEC, specPairs]] as const)
  for (const [a, b] of list)
    cases.push({
      name: `pair ${a}+${b}`,
      paths: [join(dir, `${a}.journal`), join(dir, `${b}.journal`)],
      ...(dir === APP ? { plainledger: true } : {}),
    });

for (const paths of [...severalSets, ...appSets, appEverything])
  cases.push({ name: `set ${paths.map((p) => basename(p)).join("+")}`, paths });

// The include trees of spec/hledger/probes/includes/ (includes.ts), also with their children listed first.
const trees = parityTrees();
const written = [...trees, ...childrenFirst(trees)].map((t) => ({ name: `include tree ${t.name}`, ...writeCase(t) }));
cases.push(...written);

// `--only TEXT` runs the cases whose name has TEXT in it (`--only set` for the sets of several ledgers).
const only = process.argv.includes("--only") ? (process.argv[process.argv.indexOf("--only") + 1] ?? "") : "";
const quiet = process.argv.includes("--quiet");
try {
  const selected = cases.filter((c) => c.name.includes(only));
  if (selected.length > 0) await runCases(selected, quiet);
  await runDifferences(quiet, only);
  await runBeanIncludeCases(only, quiet);
} finally {
  for (const t of written) t.dispose();
}
