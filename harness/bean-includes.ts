import { dirname, join } from "node:path";
import { treeCase, type CaseFiles, type TreeCase, type TreeFile } from "./include-tree.ts";
import {
  alignTo, beanQueries, compareAll, decodeCsv, diffHoldingRows, diffPostingAmounts, diffSetHoldings,
  firstDiff, holdingsInOrder, inSetOrder, layoutOf, loadCaseLedger, mergeLists, mergeOrder, nextDay, normalizeOurs,
  oursAsExactRows, projectBeancount, projectBeanHoldings, projectFlatPostings, runBeancountTool, runHledger, summarize,
  summedShape, sumHoldingRows, unstableFiles,
  type Finding, type FlatPosting, type Holding, type PriceDirective, type Transaction, type Verdict,
} from "./lib.ts";

/** A disk run reads only `main`. The optional control changes directives, not entry locations. */
export type BeanTree = {
  name: string;
  files: TreeFile[];
  main: string;
  manifest?: string[];
  raw?: { diagnostics?: string[]; walk?: string[]; unordered?: true; edits?: Record<string, string>; receipts?: string[][] };
  control?: { edits: Record<string, string>; walk?: string[]; diagnostics?: string[] };
  findings?: ExpectedFinding[];
  /** One explicitly named raw transaction has no booked postings and is absent on the set side. */
  unbooked?: string;
  /** Omit row comparisons only when the supplied set refuses the entire Beancount ledger. */
  refused?: true;
  date?: string;
  mixed?: MixedTree;
};

/** An hledger tree loaded in the same set as the Beancount one. */
type MixedTree = {
  main: string;
  files: TreeFile[];
  /** The manifest order of both trees' files. */
  order: string[];
  /** The accounts and commodities (`account commodity`) both ledgers hold, whose holdings are summed. */
  shared?: string[];
  /** `FILE:LINE` of the merged prices: the reference gives no location for an hledger price. */
  prices?: string[];
  /** The hledger tree is the broken one: `error FILE:LINE` or the rows of hledger on main, and the set's one finding. */
  broken?: { hledger: string[]; finding: ExpectedFinding; outside?: TreeFile[]; ours: BrokenRows };
};

/**
 * What ledgermill reads of a broken hledger tree, written by hand: the set is only compared with that ledger alone, which
 * would pass with a row lost in both. `rows` are `FILE:LINE description`, `units` are `ACCOUNT UNITS COMMODITY`.
 */
export type BrokenRows = { rows: string[]; postings: number; units: string[] };
type ExpectedFinding = Pick<Finding, "code" | "file" | "line" | "details"> & Partial<Pick<Finding, "message">>;
type Snapshot = { transactions: Transaction[]; postings: FlatPosting[]; prices: PriceDirective[] };
type ReferenceSnapshot = Snapshot & { booked: string[][] };
type ReferenceRun = Awaited<ReturnType<typeof runBeancountTool>>;

function equal(label: string, theirs: unknown, ours: unknown): void {
  const diff = firstDiff(theirs, ours);
  if (diff) throw new Error(`${label}: ${diff.replaceAll("hledger=", "expected=")}`);
}

function diagnostics(output: string, dir: string): string[] {
  if (output === "") return [];
  const lines: string[] = [];
  for (const line of output.split("\n")) {
    if (line === "" || (lines.length > 0 && /^ {3}(?:  \S|\d{4}-\d\d-\d\d )/.test(line))) continue;
    if (!/^(?:<check_closing>:0|(?:<load>|\/[^\n]+):\d+): /.test(line)) throw new Error("unreadable Beancount diagnostics (output not shown)");
    lines.push(line.replaceAll(`${dir}/`, ""));
  }
  if (!lines.length) throw new Error("unexpected whitespace-only Beancount diagnostics");
  return lines;
}

function checkedOutput(run: ReferenceRun, expectedExit: number, expected: string[], dir: string, label: string): string {
  if (run.stderr.includes("[run-ref.sh: Python source lines stripped")) throw new Error(`${label}: wrapper stripped output`);
  if (run.exitCode !== expectedExit) throw new Error(`${label}: expected exit ${expectedExit}, got ${run.exitCode} (output not shown)`);
  equal(`${label} diagnostics`, expected, diagnostics(run.stderr, dir));
  return run.stdout;
}

export function beanCaseFiles(tree: BeanTree, control = false): Required<Pick<CaseFiles, "manifest" | "reference" | "starts">> {
  const files = new Map(tree.files.map((file) => [file.name, file]));
  equal("unique tree paths", tree.files.length, files.size);
  const fileAt = (name: string) => {
    const file = files.get(name);
    if (!file) throw new Error(`unknown tree path: ${name}`);
    return file;
  };
  fileAt(tree.main);
  const names = tree.manifest ?? [...files.keys()];
  equal("unique manifest paths", names.length, new Set(names).size);
  const manifest = names.map(fileAt);
  const edits = { ...tree.raw?.edits, ...(control ? tree.control?.edits : undefined) };
  for (const name of Object.keys(edits)) fileAt(name);
  const reference = tree.files.map((f) => ({ ...f, text: edits[f.name] ?? f.text }));
  return { manifest, reference, starts: [tree.main] };
}

const entriesHeader = "id,type,filename,lineno,date,flag,payee,narration";
const postingsHeader = "id,account,posting_flag,number,currency,cost_number,cost_currency,cost_date,cost_label,number(price),currency(price),filename,lineno";
const flatHeader = "date,flag,payee,narration,account,number,currency,filename,lineno";

async function openReference({ paths, root: dir }: TreeCase, expected: string[]) {
  const [path] = paths;
  if (!path) throw new Error("missing Beancount entry point");
  const scratch = dirname(dir);
  equal("bean-check stdout", "", checkedOutput(await runBeancountTool("bean-check", [path], scratch), expected.length ? 1 : 0, expected, dir, "bean-check"));
  return async (query: string, header: string) => {
    const csv = checkedOutput(await runBeancountTool("bean-query", ["-f", "csv", path, query], scratch), 0, expected, dir, `bean-query (${header})`);
    const [columns, ...rows] = decodeCsv(csv, true);
    equal("bean-query header", header.split(","), columns);
    if (rows.some((row) => row.length !== columns?.length)) throw new Error(`bean-query (${header}): wrong column count`);
    return { csv, rows };
  };
}

type ReadReference = Awaited<ReturnType<typeof openReference>>;
async function snapshot(read: ReadReference, { paths, root }: TreeCase): Promise<ReferenceSnapshot> {
  const { reference } = layoutOf(paths);
  const names = new Map(reference.map(({ name }) => [join(root, name), name]));
  const relative = (file: string) => {
    const name = names.get(file);
    if (name === undefined) throw new Error(`unexpected reference path ${JSON.stringify(file)}`);
    return name;
  };
  const [entries, booked, flat, rates, locations] = await Promise.all([
    read(beanQueries.entries, entriesHeader),
    read(beanQueries.postings, postingsHeader),
    read(beanQueries.flat, flatHeader),
    read(beanQueries.prices, "date,currency,number(amount),currency(amount)"),
    read(beanQueries.priceLines, "date,lineno,filename"),
  ]);
  const transactions = projectBeancount(entries.csv, booked.csv);
  equal("booked posting count", booked.rows.length, transactions.reduce((n, t) => n + t.postings.length, 0));
  for (const t of transactions) t.source.file = relative(t.source.file);
  const postings = projectFlatPostings(flat.csv);
  const flatKey = (file: string, line: number, account: string, number: string, currency: string) => JSON.stringify([file, line, account, number, currency]);
  equal("raw booked/flat postings", booked.rows.map((r) => flatKey(r[11]!, Number(r[12]), r[1]!, r[3]!.trim(), r[4]!)).sort(),
    postings.map((p) => flatKey(p.file, p.line, p.account, p.number, p.currency)).sort());
  for (const p of postings) p.file = relative(p.file);
  equal("price location count", rates.rows.length, locations.rows.length);
  const prices = rates.rows.map(([date, commodity, amount, quote], i): PriceDirective => {
    const [lineDate, line, file] = locations.rows[i]!;
    equal("price location date", date, lineDate);
    return { date, commodity, rate: { quantity: amount.trim(), commodity: quote }, line: Number(line), file: relative(file) };
  });
  return { transactions, postings, prices, booked: booked.rows };
}

type LoadedLedger = ReturnType<typeof loadCaseLedger>;

function wasmLists(ledger: LoadedLedger): Snapshot {
  return {
    transactions: normalizeOurs(JSON.parse(ledger.transactions())),
    postings: JSON.parse(ledger.postings()),
    prices: JSON.parse(ledger.prices()),
  };
}

function checkIncludeRefusal(ledger: LoadedLedger, finding: Finding): void {
  const date = "2034-05-10";
  for (const [label, read] of [
    ["atCost", () => ledger.atCost()], ["value", () => ledger.value(date, "EUR")],
    ["holdings", () => ledger.holdings(JSON.stringify({ commodity: "EUR", end: date, today: date }))],
  ] as const) {
    let thrown: unknown;
    try { read(); } catch (error) { thrown = error; }
    if (!(thrown instanceof Error) || thrown instanceof WebAssembly.RuntimeError) throw new Error(`${label} did not return a finding for a failed include`);
    equal(`${label} refusal`, finding, JSON.parse(thrown.message));
  }
}

const location = (t: Transaction): string => `${t.source.file}:${t.source.line} ${t.description}`;
const txKey = (t: Transaction): string => JSON.stringify([t.date, t.source.file, t.source.line, t.description]);

function compareLists(ref: Snapshot, ours: Snapshot, names: string[]): void {
  const key = (date: string, file: string) => {
    const index = names.indexOf(file);
    if (index < 0) throw new Error(`reference row outside manifest: ${JSON.stringify(file)}`);
    return { date, file: index };
  };
  equal("transactions", inSetOrder(ref.transactions, (t) => key(t.date, t.source.file)), ours.transactions);
  equal("postings", inSetOrder(ref.postings, (p) => key(p.date, p.file)), ours.postings);
  equal("prices (reference walk)", ref.prices, ours.prices);
}

async function compareValuation(ledger: LoadedLedger, read: ReadReference, ref: ReferenceSnapshot, ours: Snapshot, date: string) {
  const commodity = "EUR";
  const question = { through: date, commodity };
  const holdingQuery = beanQueries.holdings(commodity, date);
  const [cost, value, holdings] = await Promise.all([
    read(beanQueries.cost, `${postingsHeader},amount,commodity`),
    read(beanQueries.value(date, commodity), `${postingsHeader},amount,commodity`),
    projectBeanHoldings(question, async (query) => {
      const header = query === holdingQuery ? "account,currency,units,cost_basis,cost_basis_value,market_value" : "account,currency,units";
      return (await read(query, header)).rows.map((r) => r.map((c) => c.trim()));
    }, true),
  ]);
  for (const [label, rows, answer] of [
    ["atCost", cost.rows, ledger.atCost()],
    ["value", value.rows, ledger.value(date, commodity)],
  ] as const) {
    const converted: Transaction[] = JSON.parse(answer);
    equal(`${label} transaction order`, ours.transactions.map(txKey), converted.map(txKey));
    const aligned = alignTo(converted, txKey, ref.transactions.map(txKey));
    if (!aligned) throw new Error(`${label}: transactions cannot be aligned to the reference walk`);
    equal(`${label} posting identities in reference walk`, ref.booked, rows.map((r) => r.slice(0, -2)));
    const diff = diffPostingAmounts(rows.map((r) => r.map((c) => c.trim())), ref.transactions, aligned);
    if (diff) throw new Error(`${label}: ${diff}`);
  }
  const held: Holding[] = JSON.parse(ledger.holdings(JSON.stringify({ commodity, end: nextDay(date), today: date })));
  const diff = holdingsInOrder(held) ?? diffHoldingRows(holdings, oursAsExactRows(held), "bean-query");
  if (diff) throw new Error(`holdings through ${date}: ${diff}`);
}

function checkFindings(label: string, expected: ExpectedFinding[], findings: Finding[]): void {
  equal(label, expected.map((f) => ({ ...f, severity: "error" })), findings.map((f, i) => ({
    code: f.code, file: f.file, line: f.line, severity: f.severity, details: f.details,
    ...(expected[i]?.message === undefined ? {} : { message: f.message }),
  })));
}

/** `bean` is the Beancount tree as the set holds it, `beanReference` what the reference reads for it. */
async function compareMixed(
  tree: BeanTree & { mixed: MixedTree },
  bean: CaseFiles,
  beanReference: TreeFile[],
  beanLedger: LoadedLedger,
  date: string,
): Promise<void> {
  const { mixed } = tree;
  const { broken } = mixed;
  const files = [...bean.manifest, ...mixed.files];
  const manifest = mixed.order.map((name) => {
    const file = files.find((f) => f.name === name);
    if (!file) throw new Error(`mixed tree missing ${name}`);
    return file;
  });
  equal("mixed manifest membership", files.map((f) => f.name).sort(), [...mixed.order].sort());
  const startOf = Object.fromEntries(mixed.files.map(({ name }) => [name, mixed.main]));
  const hlReference = [...mixed.files, ...(broken?.outside ?? [])];
  const hl = treeCase({ manifest: mixed.files, reference: hlReference, starts: [mixed.main], startOf });
  let both: TreeCase | undefined;
  let hledger: LoadedLedger | undefined;
  let joined: LoadedLedger | undefined;
  try {
    const q = { commodity: "EUR", end: nextDay(date), today: date };
    const compare = async (label: string, paths: TreeCase["paths"]) => {
      const verdict = summarize(await compareAll(paths, false, [{ date, commodity: q.commodity }], { holdings: [q] }));
      if (verdict.status !== "PASS") throw new Error(`${label} ${verdict.status}: ${verdict.note}`);
    };
    both = treeCase({ manifest, reference: [...beanReference, ...hlReference], starts: [...bean.starts, mixed.main], startOf });
    if (broken) {
      const theirs = await runHledger(hl.paths);
      const { name } = layoutOf(hl.paths);
      equal("hledger on the broken tree", broken.hledger, theirs.ok
        ? theirs.transactions.map((t) => `${name(t.source.file)}:${t.source.line} ${t.description}`)
        : [`error ${theirs.first?.file}:${theirs.first?.line}`]);
    } else {
      await compare("hledger tree", hl.paths);
      // The reference per ledger, merged, holdings summed.
      if (!tree.refused) await compare("mixed tree against the references", both.paths);
    }
    const { position } = layoutOf(both.paths);
    hledger = loadCaseLedger(hl.paths);
    joined = loadCaseLedger(both.paths);
    const single = wasmLists(hledger);
    const beancount = wasmLists(beanLedger);
    const hledgerFindings = broken ? [broken.finding] : [];
    checkFindings("hledger tree check", hledgerFindings, JSON.parse(hledger.check()));
    const queryJson = JSON.stringify(q);
    const held = (ledger: typeof beanLedger): Holding[] => JSON.parse(ledger.holdings(queryJson));
    if (broken) {
      equal("our rows on the broken tree", broken.ours.rows, single.transactions.map(location));
      equal("our posting count on the broken tree", broken.ours.postings, single.postings.length);
      equal("our units on the broken tree", broken.ours.units, held(hledger).map((h) => `${h.account} ${h.units} ${h.commodity}`));
    }
    const merge = <T>(lists: T[][], dateFile: (item: T) => [string, string]) => mergeLists(lists, mergeOrder(lists.map((items) => items.map((item) => {
      const [date, file] = dateFile(item);
      return { date, file: position(file) };
    }))));
    const combined = wasmLists(joined);
    // Exactly the broken side's findings: the other format adds none.
    checkFindings("mixed tree check", [...hledgerFindings, ...(tree.findings ?? [])], JSON.parse(joined.check()));
    equal("mixed tree transactions", merge([single.transactions, beancount.transactions], (t) => [t.date, t.source.file]), combined.transactions);
    equal("mixed tree postings", merge([single.postings, beancount.postings], (p) => [p.date, p.file]), combined.postings);
    equal("mixed tree prices", merge([single.prices, beancount.prices], (p) => [p.date, p.file]), combined.prices);
    if (mixed.prices) equal("mixed tree price locations", mixed.prices, combined.prices.map((p) => `${p.file}:${p.line}`));
    // A failed Beancount include refuses the valuations of the whole set.
    if (tree.refused) return checkIncludeRefusal(joined, JSON.parse(beanLedger.check())[0]);
    for (const [label, read] of [
      ["atCost", (ledger: typeof beanLedger) => ledger.atCost()],
      ["value", (ledger: typeof beanLedger) => ledger.value(date, "EUR")],
    ] as const) {
      const parts: Transaction[][] = [hledger, beanLedger].map((ledger) => JSON.parse(read(ledger)));
      equal(`mixed tree ${label}`, merge(parts, (t) => [t.date, t.source.file]), JSON.parse(read(joined)));
    }
    const { rows, summed } = sumHoldingRows([oursAsExactRows(held(hledger)), oursAsExactRows(held(beanLedger))]);
    equal("mixed tree shared holdings", [...(mixed.shared ?? [])].sort(), [...summed].map((k) => k.replace("\0", " ")).sort());
    const combinedHoldings = held(joined);
    const holdingDiff = holdingsInOrder(combinedHoldings)
      ?? diffSetHoldings(rows, combinedHoldings, new Set([...rows.keys()].filter((k) => !summed.has(k))))
      ?? summedShape(combinedHoldings, summed);
    if (holdingDiff) throw new Error(`mixed tree holdings: ${holdingDiff}`);
  } finally {
    joined?.free();
    hledger?.free();
    both?.dispose();
    hl.dispose();
  }
}

/** Compare the actual Wasm manifest to disk, keeping the raw reference walk separate from public ordering. */
export async function compareBeanTree(tree: BeanTree): Promise<Verdict> {
  let written: TreeCase | undefined;
  let control: TreeCase | undefined;
  try {
    const files = beanCaseFiles(tree);
    written = treeCase(files);
    const unstable = unstableFiles(written.paths);
    if (unstable.length) throw new Error(`answers differ between loads: ${unstable.join(", ")}`);
    const readRaw = await openReference(written, tree.raw?.diagnostics ?? []);
    const raw = await snapshot(readRaw, written);
    if (tree.raw?.walk) {
      const order = (walk: string[]) => tree.raw?.unordered ? [...walk].sort() : walk;
      equal("raw transaction walk", order(tree.raw.walk), order(raw.transactions.map(location)));
    }
    if (tree.raw?.receipts) {
      equal("raw receipt postings", tree.raw.receipts, raw.transactions.map((t) => t.postings.map((p) => {
        const [amount] = p.amounts;
        return `${p.line} ${p.account} ${amount?.quantity} ${amount?.commodity}`;
      })));
      equal("raw receipt prices", [], raw.prices);
    }

    const ledger = loadCaseLedger(written.paths);
    try {
      const findings: Finding[] = JSON.parse(ledger.check());
      checkFindings("Wasm findings", tree.findings ?? [], findings);
      const { mixed } = tree;
      const ours = wasmLists(ledger);
      if (tree.refused) {
        equal("refused Wasm ledger", { transactions: [], postings: [], prices: [] }, ours);
        if (findings[0]?.code.startsWith("include-")) checkIncludeRefusal(ledger, findings[0]);
        if (mixed) await compareMixed({ ...tree, mixed }, files, beanCaseFiles(tree).reference, ledger, tree.date ?? "2034-05-10");
        return { status: "PASS", note: "" };
      }
      let [ref, read] = [raw, readRaw];
      if (tree.control) {
        const { walk, diagnostics = [] } = tree.control;
        control = treeCase(beanCaseFiles(tree, true));
        read = await openReference(control, diagnostics);
        ref = await snapshot(read, control);
        if (walk) equal("control transaction walk", walk, ref.transactions.map(location));
        // These edits remove duplicate edges or force wildcard order, not add or delete entries.
        const byLocation = <T>(rows: T[], key: (r: T) => string) => rows.toSorted((a, b) => key(a).localeCompare(key(b)));
        equal("raw/control transactions", byLocation(raw.transactions, location), byLocation(ref.transactions, location));
        equal("raw/control flat postings", raw.postings, ref.postings);
        const priceKey = (p: PriceDirective) => `${p.file}:${p.line}`;
        equal("raw/control prices", byLocation(raw.prices, priceKey), byLocation(ref.prices, priceKey));
      }
      if (tree.unbooked) {
        const unbooked = ref.transactions.filter((t) => location(t) === tree.unbooked);
        equal("unbooked reference entry", [0], unbooked.map((t) => t.postings.length));
        ref.transactions = ref.transactions.filter((t) => location(t) !== tree.unbooked);
      }
      compareLists(ref, ours, files.manifest.map((f) => f.name));
      const date = tree.date ?? [...ref.transactions.map((t) => t.date), ...ref.prices.map((p) => p.date)].sort().at(-1);
      if (findings.length === 0 && date) await compareValuation(ledger, read, ref, ours, date);
      if (mixed) {
        if (!date || findings.length > 0) throw new Error("mixed regression needs dated activity and a clean check");
        await compareMixed({ ...tree, mixed }, files, beanCaseFiles(tree, !!tree.control).reference, ledger, date);
      }
      return { status: "PASS", note: "" };
    } finally {
      ledger.free();
    }
  } catch (error) {
    return { status: "FAIL", note: error instanceof Error ? error.message : String(error) };
  } finally {
    control?.dispose();
    written?.dispose();
  }
}
