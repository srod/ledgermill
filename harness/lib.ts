// Shared by compare.ts, fuzz.ts and real.ts: run hledger and our wasm on the same files and diff
// typed values.
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { type Case, calls, type Ledger } from "./engine.ts";
import { type CasePaths, type Layout, relativeName, writeTree } from "./include-tree.ts";

const ROOT = join(import.meta.dir, "..");

// The wasm comes from `pkg/`, built as described in harness/README.md.
const wasm = await import(join(ROOT, "pkg/ledgermill_wasm.js")).catch((error: unknown) => {
  console.error(`cannot load pkg/ledgermill_wasm.js (${error}). Build the wasm first: see harness/README.md`);
  process.exit(2);
});
wasm.initSync({ module: readFileSync(join(ROOT, "pkg/ledgermill_wasm_bg.wasm")) });

// ───────────── our typed shape (crates/ledgermill/src/model.rs) ─────────────
export type Quantity = { commodity: string; quantity: string };
export type Cost = { kind: "unit" | "total"; amount: Quantity };
export type Lot = { cost: Quantity | null; date: string | null; label: string | null };
export type Amount = { commodity: string; quantity: string; cost?: Cost; lot?: Lot };
export type Posting = {
  account: string;
  kind: string;
  comment: string;
  amounts: Amount[];
  flag?: string; // Beancount only
  line?: number; // Beancount only
};
export type Transaction = {
  date: string;
  status: "" | "!" | "*";
  flag?: string; // Beancount only
  payee?: string; // Beancount only
  description: string;
  comment: string;
  source: { file: string; line: number };
  postings: Posting[];
};
/** One row of `postings()`. */
export type FlatPosting = {
  date: string;
  flag: string; // the transaction's
  payee?: string;
  narration: string;
  account: string;
  kind: string;
  number: string;
  currency: string;
  file: string;
  line: number;
};
/** One `P` directive, as `prices()` lists it. */
export type PriceDirective = { date: string; commodity: string; rate: Quantity; file: string; line: number };
export type Finding = { code: string; severity: "error" | "warning"; file: string; line: number; message: string; details: Record<string, unknown> & { construct?: string; reason?: string; path?: string } };

export type Verdict = { status: "PASS" | "FAIL" | "SKIP"; note: string };

// ───────────── the files of a case ─────────────
/** The layout of a case: a tree's own (include-tree.ts), else the flat one, where files are told apart by their basenames. */
export function layoutOf(paths: CasePaths): Layout {
  if (paths.layout) return paths.layout;
  const read = () => paths.map((name) => ({ name, text: readFileSync(name, "utf8") }));
  return {
    get manifest() {
      return read();
    },
    get reference() {
      return read();
    },
    name: basename,
    position: (file) => manifestIndex(file, paths),
    alias: () => {},
  };
}

const filesOf = (paths: CasePaths) => layoutOf(paths).manifest.map((f) => ({ name: f.name, content: f.text }));
const textsOf = (paths: CasePaths) => layoutOf(paths).manifest.map((f) => f.text);

// ───────────── hledger side ─────────────
/** `-12.50` from mantissa -1250 and 2 places, exact (BigInt, never Number). */
export function decimalString(mantissa: bigint, places: number): string {
  const negative = mantissa < 0n;
  let digits = (negative ? -mantissa : mantissa).toString();
  if (places > 0) {
    digits = digits.padStart(places + 1, "0");
    digits = `${digits.slice(0, -places)}.${digits.slice(-places)}`;
  }
  return negative ? `-${digits}` : digits;
}

/** An integer as hledger prints it: plain (`123`) or scientific (`1.0e20`), exact either way. */
function exactInteger(text: string): bigint {
  const m = /^(-?)(\d+)(?:\.(\d+))?(?:[eE]([+-]?\d+))?$/.exec(text);
  if (!m) throw new Error(`not a number: ${text}`);
  const fraction = m[3] ?? "";
  const shift = Number(m[4] ?? 0) - fraction.length;
  if (shift < 0) throw new Error(`not an integer: ${text}`);
  return BigInt(`${m[1]}${m[2]}${fraction}${"0".repeat(shift)}`);
}

const STATUS = { Unmarked: "", Pending: "!", Cleared: "*" } as const;

// biome-ignore lint/suspicious/noExplicitAny: foreign JSON
type J = any;

function projectQuantity(a: J): Quantity {
  return {
    commodity: a.acommodity,
    quantity: decimalString(exactInteger(a.aquantity.decimalMantissa), a.aquantity.decimalPlaces),
  };
}

function projectAmount(a: J): Amount {
  const out: Amount = projectQuantity(a);
  if (a.acost) {
    const kind = a.acost.tag === "UnitCost" ? "unit" : a.acost.tag === "TotalCost" ? "total" : `?${a.acost.tag}`;
    out.cost = { kind: kind as Cost["kind"], amount: projectQuantity(a.acost.contents) };
  }
  if (a.acostbasis) {
    const b = a.acostbasis;
    out.lot = { cost: b.cbCost ? projectQuantity(b.cbCost) : null, date: b.cbDate ?? null, label: b.cbLabel ?? null };
  }
  return out;
}

const KIND: Record<string, string> = {
  RegularPosting: "regular",
  VirtualPosting: "virtual",
  BalancedVirtualPosting: "balanced-virtual",
};

/** Project `hledger print -O json` onto our Transaction shape. */
export function projectHledger(text: string): Transaction[] {
  // Quote mantissas first: JSON.parse would round anything above 2^53.
  const exact = text.replace(/"decimalMantissa":\s*([-+\d.eE]+)/g, '"decimalMantissa":"$1"');
  return (JSON.parse(exact) as J[]).map((t) => ({
    date: t.tdate,
    status: STATUS[t.tstatus as keyof typeof STATUS] ?? `?${t.tstatus}`,
    description: t.tdescription,
    comment: (t.tcomment ?? "").trim(),
    source: { file: t.tsourcepos[0].sourceName, line: t.tsourcepos[0].sourceLine },
    postings: t.tpostings.map(
      (p: J): Posting => ({
        account: p.paccount,
        kind: KIND[p.ptype] ?? `?${p.ptype}`,
        comment: (p.pcomment ?? "").trim(),
        amounts: p.pamount.map(projectAmount),
      }),
    ),
  }));
}

/** Where an error is: the file (by the name the case compares) and the line it starts on. */
export type Position = { file: string; line: number };

/**
 * Where hledger's first error is, from the first line of its stderr: `hledger: Error: FILE:LINE:COL:`
 * for a parse error or a failed assertion, `FILE:FIRST-LAST:` for a transaction that does not balance
 * (then the line is the first one); a conversion posting with a cost has no last colon. Errors that
 * name no position (a posting date on an assignment, for one) give `null`. An error in an included file
 * starts with the chain of files that include it, a line each, before its position.
 */
export function firstHledgerError(stderr: string, name: (path: string) => string = basename): Position | null {
  if (!stderr.startsWith("hledger: Error: ")) return null;
  const lines = stderr.slice("hledger: Error: ".length).split("\n");
  const at = lines.find((l) => !/^in file included from .*,$/.test(l)) ?? "";
  const m = /^(.+?):(\d+)(?:-\d+)?(?::\d+)?:?$/.exec(at);
  return m ? { file: name(m[1] as string), line: Number(m[2]) } : null;
}

type Reference = { ok: true; transactions: Transaction[] } | { ok: false; message: string; first: Position | null };

/** `extra` options go after `print`, e.g. `--cost` or `--value=2026-01-01,EUR`. */
export async function runHledger(paths: CasePaths, extra: string[] = []): Promise<Reference> {
  const proc = Bun.spawn(["hledger", "--no-conf", ...paths.flatMap((p) => ["-f", p]), "print", "-O", "json", ...extra], {
    stdout: "pipe",
    stderr: "pipe",
  });
  const [stdout, stderr, exitCode] = await Promise.all([
    new Response(proc.stdout).text(),
    new Response(proc.stderr).text(),
    proc.exited,
  ]);
  if (exitCode !== 0) return { ok: false, message: stderr.split("\n")[0] ?? "", first: firstHledgerError(stderr, layoutOf(paths).name) };
  return { ok: true, transactions: projectHledger(stdout) };
}

// ───────────── the Beancount reference ─────────────
const RUN_REF = join(ROOT, "spec/beancount/run-ref.sh");
/** The start of the line run-ref.sh adds to stderr when it dropped anything. */
const STRIPPED = "[run-ref.sh: Python source lines stripped";

/**
 * Run a Beancount reference tool. Only through run-ref.sh: a traceback's frames quote upstream source, which must not
 * reach the harness's output (CONTRIBUTING.md).
 */
export async function runBeancountTool(
  tool: "bean-check" | "bean-query" | "bean-format" | "bean-python",
  args: string[],
  treeDir?: string,
): Promise<{ stdout: string; stderr: string; exitCode: number }> {
  // Kill the wrapper and its child together. The buffers are removed with the tree on timeout.
  const bounded = treeDir === undefined ? [] : ["timeout", "-s", "KILL", "5"];
  const env = treeDir === undefined ? process.env : { ...process.env, TMPDIR: treeDir };
  const proc = Bun.spawn([...bounded, "sh", RUN_REF, tool, ...args], { stdout: "pipe", stderr: "pipe", env });
  const read = (stream: ReadableStream<Uint8Array>) => {
    const response = new Response(stream);
    return treeDir === undefined ? response.text() : response.arrayBuffer();
  };
  const [out, err, exitCode] = await Promise.all([read(proc.stdout), read(proc.stderr), proc.exited]);
  // The shell's "not found" and "not executable": as an exit status they would read as the tool rejecting the journal.
  if (exitCode === 126 || exitCode === 127)
    throw new Error(`cannot run ${tool} (exit ${exitCode}): is it installed and on PATH? See harness/README.md, Set up`);
  const decode = (output: string | ArrayBuffer) => {
    if (typeof output === "string") return output;
    try {
      return new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(output);
    } catch {
      throw new Error(`${tool}: cannot decode reference output as UTF-8`);
    }
  };
  return { stdout: decode(out), stderr: decode(err), exitCode };
}

// ───────────── our side ─────────────
/** The names of a Beancount ledger's account roots (`Ledger::roots`), in the order of the options that set them. */
export type AccountRoots = { assets: string; liabilities: string; equity: string; income: string; expenses: string };
type Loaded = {
  transactions: Transaction[];
  postings: FlatPosting[];
  prices: PriceDirective[];
  findings: Finding[];
  roots: AccountRoots | null;
};
type Ours = Loaded | { thrown: string };

/** Load the manifest of a case, never the reference's disk paths. The caller frees the ledger. */
export const loadCaseLedger = (paths: CasePaths): ReturnType<typeof wasm.load> => wasm.load(JSON.stringify(filesOf(paths)));

export function runOurs(paths: CasePaths): Ours {
  let ledger: ReturnType<typeof wasm.load> | undefined;
  try {
    ledger = loadCaseLedger(paths);
    return {
      transactions: JSON.parse(ledger.transactions()),
      postings: JSON.parse(ledger.postings()),
      prices: JSON.parse(ledger.prices()),
      findings: JSON.parse(ledger.check()),
      roots: JSON.parse(ledger.roots()),
    };
  } catch (error) {
    return { thrown: String(error) };
  } finally {
    ledger?.free();
  }
}

/** What our wasm lists for the Beancount journal `text`, as the comparison with bean-query reads it. */
export function loadedBeancount(name: string, text: string): { transactions: Transaction[]; postings: FlatPosting[]; findings: Finding[] } {
  const ledger = wasm.load(JSON.stringify([{ name, content: text }]));
  try {
    return {
      transactions: withBasenames(normalizeOurs(JSON.parse(ledger.transactions()))),
      postings: postingBasenames(JSON.parse(ledger.postings())),
      findings: JSON.parse(ledger.check()),
    };
  } finally {
    ledger.free();
  }
}

const DEFAULT_ROOTS: AccountRoots = { assets: "Assets", liabilities: "Liabilities", equity: "Equity", income: "Income", expenses: "Expenses" };

/**
 * The five root names the reference's loader ends `path` with (`options['name_assets']` and the like), which the reference gives
 * for a file it rejects too. A file with no `name_` in it is not asked: its names are the defaults.
 */
async function referenceRoots(path: string): Promise<AccountRoots> {
  if (!readFileSync(path, "utf8").includes("name_")) return DEFAULT_ROOTS;
  const script = [
    "import sys",
    "from beancount import loader",
    "o = loader.load_file(sys.argv[1])[2]",
    "import json",
    "print(json.dumps({k: o['name_' + k] for k in ('assets', 'liabilities', 'equity', 'income', 'expenses')}))",
  ].join("\n");
  const { stdout, exitCode } = await runBeancountTool("bean-python", ["-c", script, path]);
  if (exitCode !== 0) throw new Error(`bean-python failed on ${path} (exit ${exitCode}; output not shown, see EXPOSURE.md)`);
  return JSON.parse(stdout.trim().split("\n").at(-1) ?? "{}") as AccountRoots;
}

/** A difference between the reference's root names and `Ledger::roots()`, or null. */
async function rootsDifference(path: string, ours: AccountRoots | null): Promise<string | null> {
  const theirs = await referenceRoots(path);
  return firstDiff(theirs, ours) === null ? null : `roots: bean ${JSON.stringify(theirs)} ours ${JSON.stringify(ours)}`;
}

/**
 * How often a journal is loaded to ask whether it always answers the same. An answer that is one of two at even odds comes out
 * the same every time with probability 2^(1 - LOADS), under 1 in 100 from 8 loads on.
 */
export const LOADS = 8;

/** What `ask` gives, or what it throws, as one text. */
const outcome = (ask: () => string): string => {
  try {
    return ask();
  } catch (error) {
    return `threw: ${error instanceof Error ? error.message : String(error)}`;
  }
};

/**
 * Load a journal `LOADS` times through `load` and ask every method of it each time: the methods whose answer (or thrown error,
 * the one of `load` included) is not the same on every load, or an empty list.
 */
export function unstableMethods(load: () => Ledger, c: Case): string[] {
  const first = new Map<string, string>();
  const unstable = new Set<string>();
  const note = (method: string, answer: string) => {
    if (!first.has(method)) first.set(method, answer);
    else if (first.get(method) !== answer) unstable.add(method);
  };
  for (let i = 0; i < LOADS; i++) {
    let ledger: Ledger | undefined;
    note(
      "load",
      outcome(() => {
        ledger = load();
        return "loaded";
      }),
    );
    if (!ledger) continue;
    const loaded = ledger;
    for (const [method, call] of Object.entries(calls)) note(method, outcome(() => call(loaded, c)));
    loaded.free();
  }
  return [...unstable];
}

/** Every answer of our wasm for the files of a case, to compare two sets that must answer alike. */
export function ourAnswers(paths: CasePaths): Record<string, string> {
  const files = filesOf(paths);
  const dates = files.flatMap((f) => f.content.match(/^\d{4}-\d\d-\d\d/gm) ?? []).sort();
  const c = { file: "", content: "", end: dates.at(-1) ?? localToday() };
  const ledger: Ledger = wasm.load(JSON.stringify(files));
  try {
    return Object.fromEntries(Object.entries(calls).map(([method, call]) => [method, outcome(() => call(ledger, c))]));
  } finally {
    ledger.free();
  }
}

/** `unstableMethods` of the files of a case, valued at their last date. */
export function unstableFiles(paths: CasePaths): string[] {
  const files = filesOf(paths);
  const dates = files.flatMap((f) => f.content.match(/^\d{4}-\d\d-\d\d/gm) ?? []).sort();
  const c = { file: paths[0] ?? "", content: files[0]?.content ?? "", end: dates.at(-1) ?? localToday() };
  return unstableMethods(() => wasm.load(JSON.stringify(files)), c);
}

/** What `atCost()` or `value()` of our wasm gave: transactions, a refusal (the finding the core returned) or a crash. */
type Answer<T = Transaction[]> = { answer: T } | { refused: Finding } | { thrown: string };

/**
 * Load `paths` and call one of the ledger's methods that returns transactions as JSON. The wasm throws an
 * `Error` whose message is the finding as JSON when the core refuses (see crates/ledgermill-wasm/src/lib.rs).
 */
function runOursQuery<T = Transaction[]>(paths: CasePaths, call: (ledger: ReturnType<typeof wasm.load>) => string): Answer<T> {
  const files = filesOf(paths);
  let ledger: ReturnType<typeof wasm.load> | undefined;
  try {
    ledger = wasm.load(JSON.stringify(files));
    return { answer: JSON.parse(call(ledger)) };
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    try {
      const finding = JSON.parse(message) as Finding;
      if (typeof finding?.code === "string") return { refused: finding };
    } catch {
      // not a finding: a real crash
    }
    return { thrown: String(error) };
  } finally {
    ledger?.free();
  }
}

// ───────────── diff ─────────────
/** Path and values of the first difference, or null when equal. Compares source.file by basename. */
export function firstDiff(a: unknown, b: unknown, path = ""): string | null {
  if (Array.isArray(a) && Array.isArray(b)) {
    if (a.length !== b.length) return `${path || "(root)"}: length hledger=${a.length} ours=${b.length}`;
    for (let i = 0; i < a.length; i++) {
      const d = firstDiff(a[i], b[i], `${path}[${i}]`);
      if (d) return d;
    }
    return null;
  }
  if (a && b && typeof a === "object" && typeof b === "object" && !Array.isArray(a) && !Array.isArray(b)) {
    const x = a as Record<string, unknown>;
    const y = b as Record<string, unknown>;
    for (const k of new Set([...Object.keys(x), ...Object.keys(y)])) {
      const d = firstDiff(x[k], y[k], `${path}.${k}`);
      if (d) return d;
    }
    return null;
  }
  // Our JSON leaves out an absent cost or lot; hledger's projection sets neither then.
  return Object.is(a, b) ? null : `${path}: hledger=${JSON.stringify(a)} ours=${JSON.stringify(b)}`;
}

/** `1.00` is `1` and `-0.50` is `-0.5`: the value without its trailing zeros. */
export function withoutTrailingZeros(quantity: string): string {
  return quantity.includes(".") ? quantity.replace(/\.?0+$/, "") : quantity;
}

/** The transactions with every quantity (amounts, prices, lot costs) reduced to its value. */
function valuesOnly(txs: Transaction[]): Transaction[] {
  const value = (q: Quantity): Quantity => ({ ...q, quantity: withoutTrailingZeros(q.quantity) });
  return txs.map((t) => ({
    ...t,
    postings: t.postings.map((p) => ({
      ...p,
      amounts: p.amounts.map((a) => ({
        ...a,
        quantity: withoutTrailingZeros(a.quantity),
        ...(a.cost ? { cost: { ...a.cost, amount: value(a.cost.amount) } } : {}),
        ...(a.lot ? { lot: { ...a.lot, cost: a.lot.cost ? value(a.lot.cost) : null } } : {}),
      })),
    })),
  }));
}

export const withNames = (txs: Transaction[], name: (path: string) => string): Transaction[] =>
  txs.map((t) => ({ ...t, source: { ...t.source, file: name(t.source.file) } }));

export const withBasenames = (txs: Transaction[]): Transaction[] => withNames(txs, basename);

/** The first difference between the reference's transactions and ours (files by `name`), by value only with `ignorePlaces`. */
export function diffTransactions(theirs: Transaction[], mine: Transaction[], ignorePlaces: boolean, name: (path: string) => string = basename): string | null {
  const [a, b] = [withNames(theirs, name), withNames(mine, name)];
  return ignorePlaces ? firstDiff(valuesOnly(a), valuesOnly(b)) : firstDiff(a, b);
}

const postingNames = (rows: FlatPosting[], name: (path: string) => string): FlatPosting[] => rows.map((r) => ({ ...r, file: name(r.file) }));
const postingBasenames = (rows: FlatPosting[]): FlatPosting[] => postingNames(rows, basename);

// ───────────── Beancount side ─────────────
/**
 * Decode bean-query's CSV: CRLF rows, fields in double quotes when they hold a comma, a quote or
 * a newline (quotes doubled inside). Fields come back as written: the padding bean-query adds to
 * numbers is for the caller to trim.
 */
export function decodeCsv(text: string, strict = false): string[][] {
  const rows: string[][] = [];
  let row: string[] = [];
  let field = "";
  let quoted = false;
  let closed = false;
  let i = 0;
  const endField = () => {
    row.push(field);
    field = "";
    closed = false;
  };
  while (i < text.length) {
    const c = text[i] as string;
    if (quoted) {
      if (c === '"') {
        if (text[i + 1] === '"') {
          field += '"';
          i += 2;
          continue;
        }
        quoted = false;
        closed = true;
      } else {
        field += c;
      }
    } else if (c === '"') {
      if (strict && (field !== "" || closed)) throw new Error("malformed CSV: unexpected quote");
      quoted = true;
    } else if (c === ",") {
      endField();
    } else if (c === "\r" || c === "\n") {
      if (c === "\r" && text[i + 1] === "\n") i++;
      endField();
      rows.push(row);
      row = [];
    } else {
      if (strict && closed) throw new Error("malformed CSV: text after closing quote");
      field += c;
    }
    i++;
  }
  if (strict && text !== "" && !text.endsWith("\n")) throw new Error("malformed CSV: incomplete row");
  if (strict && quoted) throw new Error("malformed CSV: unclosed quote");
  if (field !== "" || row.length > 0) {
    endField();
    rows.push(row);
  }
  return rows;
}

const ENTRIES_QUERY =
  "SELECT id, type, filename, lineno, date, flag, payee, narration FROM entries WHERE type = 'transaction'";
/** The flat list: one row per booked posting, in the order `postings()` promises. */
const FLAT_POSTINGS_QUERY =
  "SELECT date, flag, payee, narration, account, number, currency, filename, lineno ORDER BY date, filename, lineno";
const POSTINGS_QUERY =
  "SELECT id, account, posting_flag, number, currency, cost_number, cost_currency, cost_date, cost_label, number(price), currency(price), filename, lineno FROM postings";

/** Rows of a CSV as objects keyed by column name. bean-query prints its errors in front of the CSV, so decoding starts at the header. */
function csvRows(csv: string, header: string): Record<string, string>[] {
  const at = csv.indexOf(header);
  if (at < 0) throw new Error(`no CSV header "${header}" in: ${csv.slice(0, 200)}`);
  const [names = [], ...data] = decodeCsv(csv.slice(at));
  return data.map((cells) => Object.fromEntries(names.map((n, i) => [n, cells[i] ?? ""])) as Record<string, string>);
}

/** Project the result of `FLAT_POSTINGS_QUERY` onto our FlatPosting shape; the padding around numbers is trimmed. */
export function projectFlatPostings(csv: string): FlatPosting[] {
  return csvRows(csv, "date,flag,payee,narration,account").map((r) => {
    const row: FlatPosting = {
      date: r.date as string,
      flag: r.flag as string,
      narration: r.narration as string,
      account: r.account as string,
      kind: "regular",
      number: (r.number as string).trim(),
      currency: r.currency as string,
      file: r.filename as string,
      line: Number(r.lineno),
    };
    // bean-query prints a missing payee as an empty field, like an empty one.
    if (r.payee) row.payee = r.payee;
    return row;
  });
}

/**
 * Join the two query results on `id` (a transaction without postings stays) and project them onto our
 * Transaction shape. bean-query prints its errors in front of the CSV, so decoding starts at the header.
 */
export function projectBeancount(entriesCsv: string, postingsCsv: string): Transaction[] {
  const postings = csvRows(postingsCsv, "id,account,posting_flag");
  const byId = new Map<string, Record<string, string>[]>();
  for (const p of postings) byId.set(p.id as string, [...(byId.get(p.id as string) ?? []), p]);
  return csvRows(entriesCsv, "id,type,filename").map((e) => {
    const flag = e.flag as string;
    const tx: Transaction = {
      date: e.date as string,
      status: flag === "*" || flag === "!" ? flag : "",
      flag,
      description: e.narration as string,
      comment: "",
      source: { file: e.filename as string, line: Number(e.lineno) },
      postings: (byId.get(e.id as string) ?? []).map((p): Posting => {
        const amount: Amount = { commodity: p.currency as string, quantity: (p.number as string).trim() };
        if (p["currency(price)"]) {
          amount.cost = {
            kind: "unit",
            amount: { commodity: p["currency(price)"], quantity: (p["number(price)"] as string).trim() },
          };
        }
        if (p.cost_number?.trim()) {
          amount.lot = {
            cost: { commodity: p.cost_currency as string, quantity: p.cost_number.trim() },
            date: p.cost_date || null,
            label: p.cost_label || null,
          };
        }
        const posting: Posting = {
          account: p.account as string,
          kind: "regular",
          comment: "",
          amounts: [amount],
          line: Number(p.lineno),
        };
        if (p.posting_flag) posting.flag = p.posting_flag;
        return posting;
      }),
    };
    // bean-query prints a missing payee as an empty field, like an empty one.
    if (e.payee) tx.payee = e.payee;
    return tx;
  });
}

/**
 * The file (basename) and line of the first error `bean-check` printed. Its errors are lines
 * `FILE:LINE: MESSAGE`, each followed by a copy of the directive it is about (indented) and a blank
 * line, in the order the reference found them; line 0 is a file-level error.
 */
export function firstBeancountError(output: string, skip?: RegExp, name: (path: string) => string = basename): { file: string; line: number } | null {
  for (const text of output.split("\n")) {
    const m = /^(\S.*?):(\d+): /.exec(text);
    if (m && !skip?.test(text)) return { file: name(m[1] as string), line: Number(m[2]) };
  }
  return null;
}

/** `firstOther` is the first error that is not a missing `document` file, which we never report (we do not look at files). */
type Rejection = {
  message: string;
  first: { file: string; line: number } | null;
  firstOther?: { file: string; line: number } | null;
  crashed?: true;
};

/** The start of the note, or of the error, for a journal the reference fails on without naming a line: a Python traceback. */
export const CRASHED = "the reference crashed";

/** The exception a crashed tool ended with: run-ref.sh has taken the frames out. */
const exception = (stderr: string): string => stderr.split("\n").find((l) => l.trim() && !l.startsWith("[run-ref.sh")) ?? "";

/** What bean-check says: `null` when it accepts the journal, else its first line and its first error. */
async function runBeanCheck(path: string, name?: (path: string) => string): Promise<Rejection | null> {
  // bean-query exits 0 even for an invalid journal, so bean-check decides.
  const { stdout, stderr, exitCode } = await runBeancountTool("bean-check", [path]);
  if (exitCode === 0) return null;
  const printed = stdout + stderr;
  // A crash is a rejection with no error line: never to be read as an answer about the journal.
  if (firstBeancountError(printed) === null) return { message: exception(stderr), first: null, crashed: true };
  return {
    message: printed.split("\n").find((l) => l.trim()) ?? "",
    first: firstBeancountError(printed, undefined, name),
    firstOther: firstBeancountError(printed, /: File does not exist/, name),
  };
}

/** What bean-query lists for a journal (bean-query prints errors in front of the CSV, and still lists the rest). */
export async function queryBeancount(path: string): Promise<{ transactions: Transaction[]; postings: FlatPosting[] }> {
  const [entries, postings, flat] = await Promise.all([
    runBeancountTool("bean-query", ["-f", "csv", path, ENTRIES_QUERY]),
    runBeancountTool("bean-query", ["-f", "csv", path, POSTINGS_QUERY]),
    runBeancountTool("bean-query", ["-f", "csv", path, FLAT_POSTINGS_QUERY]),
  ]);
  // bean-query exits 0 for a journal with errors, so anything else is a crash, and its lists are not an answer.
  const crash = [entries, postings, flat].find((run) => run.exitCode !== 0);
  if (crash) throw new Error(`${CRASHED}: ${exception(crash.stderr)}`);
  return {
    transactions: projectBeancount(entries.stdout, postings.stdout),
    postings: projectFlatPostings(flat.stdout),
  };
}

/** The findings of a file the parser gave up on: ledgermill returns no transaction for it, though bean-query lists some. */
const PARSE_LEVEL = new Set(["parse-error", "invalid-account-name", "unbalanced-push", "duplicate-metadata"]);

/**
 * The booking errors after which both lists have the same rows: two elided postings, whose transaction both leave out, and a cost and
 * a price in two currencies and no units at a cost, whose transaction both book.
 */
const LISTED_ALIKE = new Set(["ambiguous-auto-posting", "cost-and-price-currencies-differ", "zero-amount-at-cost"]);

/** Whether the posting on the line has a cost before its price, outside strings and the comment. */
const pricedAtCost = (line: string) => /\{[^@]*@/.test(line.replace(/"[^"]*"/g, "").replace(/;.*/, ""));

/**
 * Whether to diff what bean-query lists for a journal bean-check rejects. Only when the file was booked
 * and bean-query's list is the one we build:
 * - no parse-level error (the parser gives up on the whole file, bean-query lists part of it);
 * - no booking error but those of `LISTED_ALIKE`, and a negative price next to a cost, whose transaction
 *   both book (`text`, the journal, says which have one). For the others bean-query keeps the transaction,
 *   often with its postings unbooked or missing, and we leave it out.
 * The errors of the checks (accounts, currencies, assertions, unused pads, unbalanced transactions) leave
 * the list as it is for an accepted journal, padding included.
 */
export function listsComparable(errors: Finding[], text = ""): boolean {
  const lines = text.split("\n");
  const alike = (f: Finding) =>
    LISTED_ALIKE.has(f.details.reason ?? "") || (f.details.reason === "negative-price" && pricedAtCost(lines[f.line - 1] ?? ""));
  return !errors.some((f) => PARSE_LEVEL.has(f.code) || (f.code === "booking-error" && !alike(f)));
}

/** What our side reports for a Beancount journal, in the shape the reference gives. */
export function normalizeOurs(txs: Transaction[]): Transaction[] {
  return txs.map((t) => {
    const { payee, ...rest } = t;
    return payee ? { ...rest, payee } : rest;
  });
}

/**
 * The reference rejects the journal: our first error must be on the same file and line as its first.
 * An error-free result is a FAIL, except when the reference's error is a missing `document` file and we
 * read the directive and warn: we do not look at files, so that one is a SKIP.
 */
export function compareFirstError(
  ref: Rejection,
  errors: Finding[],
  findings: Finding[],
  name: (path: string) => string = basename,
): Verdict {
  const ours = errors[0];
  const ignored = findings.find((f) => f.code === "ignored-syntax" && f.details.construct === "document");
  // The missing files are errors of the reference that we cannot report: when it has others, ours is compared with the first of those.
  const forgiven = ignored !== undefined && ref.message.includes("File does not exist");
  const first = forgiven && ref.firstOther !== undefined ? ref.firstOther : ref.first;
  if (!ours) {
    if (forgiven && (ref.firstOther === undefined || first === null))
      return { status: "SKIP", note: `ignored: document (we do not look at files): ${ref.message}` };
    return { status: "FAIL", note: `reference rejects (${ref.message}), ours reports no error` };
  }
  if (!first) return { status: "FAIL", note: `cannot read the first error of: ${ref.message}` };
  const mine = `${name(ours.file)}:${ours.line}`;
  const theirs = `${first.file}:${first.line}`;
  if (mine === theirs) return { status: "PASS", note: "both fail, same first error" };
  return { status: "FAIL", note: `first error: bean-check ${theirs} (${ref.message}), ours ${ours.code} at ${mine}` };
}

/**
 * hledger rejects the journal: our first error-severity finding (`check()` for hledger is in hledger's
 * own order) must be on the same file and line as its first error, when it names one. Errors of
 * ours that say "not supported yet" agree with nothing (SKIP); no error at all is a FAIL; a reference
 * error with no position (a posting date on an assignment) is matched by "both fail" only.
 */
export function compareRejection(
  ref: { message: string; first: Position | null },
  errors: Finding[],
  name: (path: string) => string = basename,
): Verdict {
  const ours = errors[0];
  if (!ours) return { status: "FAIL", note: `hledger fails (${ref.message}), ours reports no error` };
  if (ours.code === "unsupported-syntax")
    return { status: "SKIP", note: `unsupported: ${ours.details.construct ?? "?"} (hledger fails)` };
  if (!ref.first) return { status: "PASS", note: "both fail" };
  const mine = `${name(ours.file)}:${ours.line}`;
  const theirs = `${ref.first.file}:${ref.first.line}`;
  if (mine === theirs) return { status: "PASS", note: "both fail, same first error" };
  return { status: "FAIL", note: `first error: hledger ${theirs} (${ref.message}), ours ${ours.code} at ${mine}` };
}

/** The start of the note when one side lists no transaction at all of a journal both reject. */
export const ALL_HIDDEN = "one side lists no transaction";

/**
 * For a journal whose lists are not diffed: a refusal that hides every transaction, where the reference drops only the bad ones, would
 * pass. A parse-level error does hide them all, and a reference with a single transaction may keep the bad one we leave out.
 */
export async function hiddenDifference(path: string, errors: Finding[], mine: number): Promise<Verdict | null> {
  if (errors.some((f) => PARSE_LEVEL.has(f.code))) return null;
  try {
    const theirs = (await queryBeancount(path)).transactions.length;
    if ((mine === 0 && theirs > 1) || (theirs === 0 && mine > 0)) return { status: "FAIL", note: `${ALL_HIDDEN} (bean-query ${theirs}, ours ${mine})` };
    return null;
  } catch (error) {
    return failed(error);
  }
}

/** The verdict of a Beancount case, and whether bean-check accepts the journal and we list what bean-query lists (the other reads start from there). */
async function compareBeancountCase(path: string): Promise<{ verdict: Verdict; agreed: boolean; ours?: Loaded; accepted: boolean }> {
  const rejection = await runBeanCheck(path);
  const ours = runOurs([path]);
  const accepted = !rejection;
  const no = (verdict: Verdict) => ({ verdict, agreed: false, accepted });
  if ("thrown" in ours) return no({ status: "FAIL", note: `wasm threw: ${ours.thrown}` });
  if (rejection?.crashed) return no({ status: "FAIL", note: `${CRASHED}: ${rejection.message}` });
  const errors = ours.findings.filter((f) => f.severity === "error");
  const unsupported = ours.findings.find((f) => f.code === "unsupported-syntax");
  if (unsupported) return no({ status: "SKIP", note: `unsupported: ${unsupported.details.construct ?? "?"}` });
  const rootsDiff = await rootsDifference(path, ours.roots);
  if (rootsDiff) return no({ status: "FAIL", note: rootsDiff });
  if (rejection) {
    const verdict = compareFirstError(rejection, errors, ours.findings);
    if (verdict.status !== "PASS") return no(verdict);
    if (!listsComparable(errors, readFileSync(path, "utf8"))) return no((await hiddenDifference(path, errors, ours.transactions.length)) ?? verdict);
  } else if (errors[0]) {
    return no({ status: "FAIL", note: `ours reports ${errors[0].code} at line ${errors[0].line}, bean-check accepts` });
  }
  let ref: Awaited<ReturnType<typeof queryBeancount>>;
  try {
    ref = await queryBeancount(path);
  } catch (error) {
    return no(failed(error));
  }
  const diff = firstDiff(withBasenames(ref.transactions), withBasenames(normalizeOurs(ours.transactions)));
  if (diff) return no({ status: "FAIL", note: diff });
  const postingsDiff = firstDiff(postingBasenames(ref.postings), postingBasenames(ours.postings));
  if (postingsDiff) return no({ status: "FAIL", note: `postings: ${postingsDiff}` });
  if (rejection) return no({ status: "PASS", note: "both fail, same first error, same lists" });
  return { verdict: { status: "PASS", note: "" }, agreed: true, ours, accepted };
}

// ───────────── format ─────────────
/** `a` and `b` are the same text once every whitespace character is removed. */
export const sameWithoutWhitespace = (a: string, b: string): boolean => a.replace(/\s+/g, "") === b.replace(/\s+/g, "");

/**
 * Beancount only: how our text compares with `bean-format`'s. `equal`: the same once line endings and the final newline
 * are alike; `design`: different, for a reason the spec gives (`designDifference`); `none`: no `bean-format` output to
 * compare with (it stops, the file is not UTF-8 or has a BOM, or it changes more than whitespace).
 */
export type BeanFormatReference = "equal" | "design" | "none";

/**
 * What `format()` did to the files of a case: the verdict, and whether any file changed (else it came back as it went in).
 * `reference` is set for a Beancount file only.
 */
export type FormatCheck = { verdict: Verdict; changed: boolean; reference?: BeanFormatReference };

/** `bean-format` rewrites CR and CRLF to LF and adds the final newline; ours keeps both, so the comparison turns ours into its shape. */
export function likeBeanFormat(text: string): string {
  const lf = text.replace(/\r\n?/g, "\n");
  return lf === "" || lf.endsWith("\n") ? lf : `${lf}\n`;
}

/** A string of the text runs over a line break (`"` closes it, `\` escapes, `;` outside a string starts a comment). */
export function hasMultilineString(text: string): boolean {
  let inString = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (inString) {
      if (c === "\\") {
        if (text[i + 1] === "\n") return true;
        i++;
      } else if (c === '"') inString = false;
      else if (c === "\n") return true;
    } else if (c === '"') inString = true;
    else if (c === ";") {
      i = text.indexOf("\n", i);
      if (i < 0) return false;
    }
  }
  return false;
}

/** The account lines (an indent, then an account) all have the same indent, in characters: the case where our column is `bean-format`'s. */
export function hasOneIndent(text: string): boolean {
  const indents = new Set<number>();
  for (const m of text.matchAll(/^([ \t]+)\p{Lu}[\p{L}\p{N}-]*:/gmu)) indents.add((m[1] as string).length);
  return indents.size <= 1;
}

/**
 * Why our output may differ from `bean-format`'s although only alignment is at stake (`spec/beancount/format.md`), or null
 * when it must be equal: we return a file we refuse or cannot parse as it was (`read` is false); `bean-format` rewrites a
 * line inside a multi-line string, we do not; its column is worked out from the indents as written, ours from the usual one
 * (the same when the account lines have one indent).
 */
export function designDifference(original: string, read: boolean): string | null {
  if (!read) return "refused or unparsable, returned unchanged";
  if (hasMultilineString(original)) return "multi-line string";
  if (!hasOneIndent(original)) return "several indents";
  return null;
}

/** The text `bean-format` prints for the file, or null: a BOM or non-UTF-8 bytes (it crashes on some of them), or a non-zero exit. Its stderr is never shown. */
async function runBeanFormat(path: string, bytes: Buffer): Promise<string | null> {
  if (bytes.subarray(0, 3).equals(Buffer.from([0xef, 0xbb, 0xbf]))) return null;
  try {
    new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return null;
  }
  const { stdout, exitCode } = await runBeancountTool("bean-format", [path]);
  return exitCode === 0 ? stdout : null;
}

function firstLineDiff(theirs: string, ours: string): string {
  const [x, y] = [theirs.split("\n"), ours.split("\n")];
  const i = Array.from({ length: Math.max(x.length, y.length) }, (_, k) => k).find((k) => x[k] !== y[k]) ?? 0;
  return `line ${i + 1}: bean-format=${JSON.stringify(x[i])} ours=${JSON.stringify(y[i])}`;
}

/** What bean-check and bean-query say about one file: its rejection, and the lists (null when bean-query printed no CSV). */
async function beanSnapshot(path: string) {
  const rejection = await runBeanCheck(path);
  const lists = await queryBeancount(path).catch(() => null);
  return { rejection, lists };
}

/**
 * Format a Beancount file and check that: formatting again changes nothing, only whitespace changed, bean-check and
 * bean-query read the same from the formatted file as from the original (a rejected file is rejected at the same first
 * error), and the text equals `bean-format`'s unless `designDifference` says it may differ.
 */
async function compareBeancountFormat(path: string): Promise<FormatCheck> {
  const bytes = readFileSync(path);
  const original = bytes.toString("utf8");
  const name = basename(path);
  const fail = (note: string, changed = true): FormatCheck => ({ verdict: { status: "FAIL", note }, changed, reference: "none" });
  let formatted: string;
  try {
    formatted = wasm.format(path, original);
  } catch (error) {
    return fail(`format threw: ${error}`, false);
  }
  const changed = formatted !== original;
  if (wasm.format(path, formatted) !== formatted) return fail(`${name}: format is not idempotent`, changed);
  if (!sameWithoutWhitespace(original, formatted)) return fail(`${name}: more than whitespace changed`, changed);
  if (changed) {
    const dir = mkdtempSync(join(tmpdir(), "ledgermill-format-"));
    try {
      const [before, after] = ["original", "formatted"].map((kind) => {
        mkdirSync(join(dir, kind));
        const file = join(dir, kind, name);
        writeFileSync(file, kind === "original" ? original : formatted);
        return file;
      }) as [string, string];
      const [x, y] = [await beanSnapshot(before), await beanSnapshot(after)];
      if (!x.rejection !== !y.rejection)
        return fail(`bean-check ${x.rejection ? "rejects the original, accepts the formatted" : "accepts the original, rejects the formatted"}`);
      if (x.rejection && y.rejection) {
        const [a, b] = [x.rejection.first ?? x.rejection.message.replaceAll(dir, ""), y.rejection.first ?? y.rejection.message.replaceAll(dir, "")];
        if (JSON.stringify(a) !== JSON.stringify(b)) return fail(`first error moved: ${JSON.stringify(a)} became ${JSON.stringify(b)}`);
      }
      if (!x.lists !== !y.lists) return fail("bean-query lists rows for only one of the two");
      if (x.lists && y.lists) {
        const diff =
          firstDiff(withBasenames(x.lists.transactions), withBasenames(y.lists.transactions)) ??
          firstDiff(postingBasenames(x.lists.postings), postingBasenames(y.lists.postings));
        if (diff) return fail(`bean-query reads other rows (original, formatted) ${diff}`);
      }
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }
  const pass = (reference: BeanFormatReference): FormatCheck => ({ verdict: { status: "PASS", note: "" }, changed, reference });
  const theirs = await runBeanFormat(path, bytes);
  if (theirs === null || !sameWithoutWhitespace(original, theirs)) return pass("none");
  const [mine, expected] = [likeBeanFormat(formatted), likeBeanFormat(theirs)];
  if (mine === expected) return pass("equal");
  const ours = runOurs([path]);
  const read = !("thrown" in ours) && !ours.findings.some((f) => f.code === "unsupported-syntax" || (f.severity === "error" && PARSE_LEVEL.has(f.code)));
  const reason = designDifference(original, read);
  if (reason) return pass("design");
  return fail(`differs from bean-format (alignment only): ${firstLineDiff(expected, mine)}`);
}

/**
 * Format each file (`format(name, content)` of the wasm; a Beancount file: `compareBeancountFormat`) and check that: formatting again changes nothing, the
 * text differs only in whitespace, and hledger reads the same transactions (source lines included) from the formatted
 * files as from the originals, or rejects both with the same first error. Both sets are written to a temp dir under
 * the same basenames (one subdirectory per file, so that a file given twice stays twice).
 */
export async function compareFormat(paths: CasePaths): Promise<FormatCheck> {
  const [only] = paths;
  if (only !== undefined && paths.length === 1 && isBeancountPath(only)) return compareBeancountFormat(only);
  // A tree: every file on disk is formatted, and the reference reads the formatted tree from its starts.
  const tree = paths.layout;
  const names: string[] = tree ? tree.reference.map((f) => f.name) : paths;
  const originals = tree ? tree.reference.map((f) => f.text) : paths.map((path) => readFileSync(path, "utf8"));
  const fail = (note: string, changed = true): FormatCheck => ({ verdict: { status: "FAIL", note }, changed });
  let formatted: string[];
  try {
    formatted = names.map((path, i) => wasm.format(path, originals[i]));
  } catch (error) {
    return fail(`format threw: ${error}`, false);
  }
  const changed = formatted.some((text, i) => text !== originals[i]);
  for (const [i, path] of names.entries()) {
    const name = layoutOf(paths).name(path);
    const again = wasm.format(path, formatted[i]);
    if (again !== formatted[i]) return fail(`${name}: format is not idempotent`, changed);
    if (!sameWithoutWhitespace(originals[i] as string, formatted[i] as string)) return fail(`${name}: more than whitespace changed`, changed);
  }
  const dir = mkdtempSync(join(tmpdir(), "ledgermill-format-"));
  try {
    const real = realpathSync(dir);
    const write = (kind: string, texts: string[]): CasePaths => {
      if (!tree)
        return texts.map((text, i) => {
          const folder = join(dir, kind, String(i));
          mkdirSync(folder, { recursive: true });
          const file = join(folder, basename(paths[i] as string));
          writeFileSync(file, text);
          return file;
        });
      const root = join(real, kind);
      writeTree(root, texts.map((text, i) => ({ name: names[i] as string, text })));
      const starts: CasePaths = paths.map((path) => join(root, tree.name(path)));
      starts.layout = { ...tree, name: (path) => relativeName(root, path) };
      return starts;
    };
    const [before, after] = [await runHledger(write("original", originals)), await runHledger(write("formatted", formatted))];
    const clean = (message: string) => message.replaceAll(real, "").replaceAll(dir, "");
    let verdict: Verdict = { status: "PASS", note: "" };
    if (before.ok && after.ok) {
      // A tree's paths still carry their root here: take each side's own off.
      const under = (kind: string) => (path: string) => (tree ? relativeName(join(real, kind), path) : basename(path));
      const diff = firstDiff(withNames(before.transactions, under("original")), withNames(after.transactions, under("formatted")));
      if (diff) verdict = { status: "FAIL", note: `hledger reads other transactions (hledger=original, ours=formatted) ${diff}` };
    } else if (!before.ok && !after.ok) {
      const [x, y] = [before.first ?? clean(before.message), after.first ?? clean(after.message)];
      if (JSON.stringify(x) !== JSON.stringify(y)) verdict = { status: "FAIL", note: `first error moved: ${JSON.stringify(x)} became ${JSON.stringify(y)}` };
    } else {
      verdict = { status: "FAIL", note: `hledger ${before.ok ? "accepts the original, rejects the formatted" : "rejects the original, accepts the formatted"}: ${before.ok ? clean((after as { message: string }).message) : clean(before.message)}` };
    }
    return { verdict, changed };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

// ───────────── the verdict ─────────────
export const isBeancountPath = (path: string): boolean => /\.(beancount|bean)$/i.test(path);

/**
 * Compare one case. `ignorePlaces` compares quantities by value only: for the journals where hledger
 * adds sub-accounts in an order we do not know, so that a sum can differ in its places (see
 * spec/hledger/assignments.md).
 */
export async function compareCase(paths: string[], ignorePlaces = false): Promise<Verdict> {
  return (await compareRaw(paths, ignorePlaces)).verdict;
}

/** The verdict of a hledger case, and whether hledger accepts the journal and we agree with it (the other comparisons start from there). */
async function compareRaw(
  paths: string[],
  ignorePlaces: boolean,
): Promise<{ verdict: Verdict; agreed: boolean; ours?: Loaded; accepted?: boolean }> {
  const [first] = paths;
  if (first !== undefined && paths.length === 1 && isBeancountPath(first)) return compareBeancountCase(first);
  const ref = await runHledger(paths);
  const ours = runOurs(paths);
  const { name } = layoutOf(paths);
  const no = (verdict: Verdict) => ({ verdict, agreed: false });
  if ("thrown" in ours) return no({ status: "FAIL", note: `wasm threw: ${ours.thrown}` });
  const errors = ours.findings.filter((f) => f.severity === "error");

  const unsupported = ours.findings.find((f) => f.code === "unsupported-syntax");
  if (!ref.ok) return no(compareRejection(ref, errors, name));
  if (unsupported) return no({ status: "SKIP", note: `unsupported: ${unsupported.details.construct ?? "?"}` });
  if (errors[0]) return no({ status: "FAIL", note: `ours reports ${errors[0].code} at line ${errors[0].line}, hledger accepts` });
  const diff = diffTransactions(ref.transactions, ours.transactions, ignorePlaces, name);
  if (diff) return no({ status: "FAIL", note: diff });
  return { verdict: { status: "PASS", note: ignorePlaces ? "same values (places may differ)" : "" }, agreed: true, ours };
}

// ───────────── postings and prices ─────────────
/** One row of `hledger print --location -O csv`, as `spec/hledger/postings-flat.md` reads it. */
export type HledgerRow = {
  txn: number; // `txnidx`
  date: string;
  status: string;
  description: string;
  account: string; // without brackets
  kind: string;
  number: string; // exact, with a point
  commodity: string;
  file: string; // the file as given to us
  first: number; // the transaction's header line
  last: number; // its last line
};

/** The kind of a CSV account and its name: `(a)` is virtual, `[a]` balanced virtual, anything else regular. */
export function csvAccount(text: string): { account: string; kind: string } {
  if (text.length >= 2 && text.startsWith("(") && text.endsWith(")")) return { account: text.slice(1, -1), kind: "virtual" };
  if (text.length >= 2 && text.startsWith("[") && text.endsWith("]")) return { account: text.slice(1, -1), kind: "balanced-virtual" };
  return { account: text, kind: "regular" };
}

/**
 * The file name we were given for the path hledger resolved: the same string when it is absolute, else the
 * one the path ends with after a `/` (a relative name is joined to the working directory, unnormalized).
 */
export function givenName(resolved: string, given: string[]): string {
  const hit = given.find((g) => g === resolved) ?? given.find((g) => resolved.endsWith(`/${g}`));
  if (hit === undefined) throw new Error(`hledger file ${resolved} is none of ${given.join(", ")}`);
  return hit;
}

/** Decode `print --location -O csv`: the last line of `comment` is `location: FILE:FIRST-LAST`. */
export function decodeHledgerPostings(
  csv: string,
  given: string[],
  naming: (resolved: string) => string = (resolved) => givenName(resolved, given),
): HledgerRow[] {
  const [names = [], ...data] = decodeCsv(csv);
  return data
    .filter((cells) => cells.length > 1)
    .map((cells) => {
      const r = Object.fromEntries(names.map((n, i) => [n, cells[i] ?? ""])) as Record<string, string>;
      const location = (r.comment ?? "").split("\n").at(-1) ?? "";
      const m = /^location: (.*):(\d+)-(\d+)$/s.exec(location);
      if (!m) throw new Error(`no location in comment: ${r.comment}`);
      return {
        txn: Number(r.txnidx),
        date: r.date as string,
        status: r.status as string,
        description: r.description as string,
        ...csvAccount(r.account as string),
        number: (r.amount as string).replace(",", "."),
        commodity: r.commodity as string,
        file: naming(m[1] as string),
        first: Number(m[2]),
        last: Number(m[3]),
      };
    });
}

/**
 * Our rows against hledger's, row by row: everything the CSV has (date, status, description, account and kind, exact
 * quantity, commodity, file), and for the line hledger does not give: it lies inside the transaction (`FIRST+1..=LAST`)
 * and never goes back within one transaction (rows are grouped by `txnidx`). Null when equal.
 */
export function diffPostings(theirs: HledgerRow[], ours: FlatPosting[]): string | null {
  if (theirs.length !== ours.length) return `length hledger=${theirs.length} ours=${ours.length}`;
  for (const [i, t] of theirs.entries()) {
    const o = ours[i] as FlatPosting;
    const expected = {
      date: t.date,
      flag: t.status,
      narration: t.description,
      account: t.account,
      kind: t.kind,
      number: t.number,
      currency: t.commodity,
      file: t.file,
    };
    const { line, payee, ...rest } = o;
    const d = firstDiff(expected, payee === undefined ? rest : { ...rest, payee }, `[${i}]`);
    if (d) return d;
    if (line <= t.first || line > t.last) return `[${i}].line: ${line} is outside ${t.first + 1}..=${t.last} (${t.description})`;
    const before = theirs[i - 1];
    if (before && before.txn === t.txn && line < (ours[i - 1] as FlatPosting).line)
      return `[${i}].line: ${line} goes back inside a transaction (after ${(ours[i - 1] as FlatPosting).line})`;
  }
  return null;
}

async function runHledgerText(paths: string[], args: string[]): Promise<{ stdout: string; stderr: string; exitCode: number }> {
  const proc = Bun.spawn(["hledger", "--no-conf", ...paths.flatMap((p) => ["-f", p]), ...args], { stdout: "pipe", stderr: "pipe" });
  const [stdout, stderr, exitCode] = await Promise.all([new Response(proc.stdout).text(), new Response(proc.stderr).text(), proc.exited]);
  return { stdout, stderr, exitCode };
}

/** How `print --location` names a file: a tree's path inside the set, else the name we were given. */
const locationNames = (paths: CasePaths): ((resolved: string) => string) | undefined => paths.layout?.name;

/** `Ledger::postings()` against `hledger print --location -O csv`, for a journal hledger accepts. */
export async function comparePostings(paths: CasePaths, ours: FlatPosting[]): Promise<Verdict> {
  const ref = await runHledgerText(paths, ["print", "--location", "-O", "csv"]);
  if (ref.exitCode !== 0) return { status: "FAIL", note: `hledger fails (${ref.stderr.split("\n")[0]}) where plain print passes` };
  const diff = diffPostings(decodeHledgerPostings(ref.stdout, paths, locationNames(paths)), ours);
  return diff ? { status: "FAIL", note: diff } : { status: "PASS", note: "" };
}

/** One row of `hledger prices` (the second run): `P DATE FROM RATE TO`, names without their quotes. */
export type PriceRow = { date: string; commodity: string; rate: Quantity };

const unquote = (name: string): string => (name.startsWith('"') ? name.slice(1, -1) : name);

/**
 * Decode the rows of `hledger prices` as the second run of `spec/hledger/prices-list.md` prints them (the rate as
 * `NUMBER COMMODITY`, a quoted name keeping its quotes). The commodity before the rate is accepted too.
 */
export function decodePrices(text: string): PriceRow[] {
  return text
    .split("\n")
    .filter((l) => l !== "")
    .map((l) => {
      // `s`: a carriage return that ends the journal is part of the commodity it touches, and `.` must take it.
      const m = /^P (\S+) ("[^"]*"|[^ ]*) (.*)$/s.exec(l);
      if (!m) throw new Error(`not a P row: ${l}`);
      const rate = m[3] as string;
      const after = /^(-?[0-9][0-9.]*)(?: (.*))?$/s.exec(rate);
      const before = /^("[^"]*"|[^\s\d-]\S*) (-?[0-9][0-9.]*)$/.exec(rate);
      if (!after && !before) throw new Error(`cannot read the rate of: ${l}`);
      const [quantity, commodity] = after ? [after[1], after[2] ?? ""] : [before?.[2], before?.[1]];
      return { date: m[1] as string, commodity: unquote(m[2] as string), rate: { commodity: unquote(commodity as string), quantity: quantity as string } };
    });
}

/**
 * The commodity of the rate column of a first-run row (`RATE COMM` or `COMM RATE`; a quoted name keeps its quotes). A comma
 * never starts a number here, it is the commodity `,` (`,5` is 5 of `,`).
 */
export function rateCommodity(row: string): string {
  const rate = row.replace(/^P \S+ ("[^"]*"|[^ ]*) ?/, "");
  return /^[-+0-9.]/.test(rate) ? rate.replace(/^[-+0-9., ]*[0-9.,] ?/, "") : rate.replace(/ ?[-+]? ?[0-9][-+0-9.,eE ]*$/, "");
}

/** `hledger prices`, twice: the second with `-c "1.000000000000000000 COMM"` per rate commodity (spec/hledger/show-prices.sh). */
async function runHledgerPrices(paths: string[]): Promise<{ ok: true; rows: PriceRow[] } | { ok: false; message: string }> {
  const first = await runHledgerText(paths, ["prices", "--color=n"]);
  if (first.exitCode !== 0) return { ok: false, message: first.stderr.split("\n")[0] ?? "" };
  const lines = first.stdout.split("\n").filter((l) => l !== "");
  const commodities = [...new Set(lines.map(rateCommodity))];
  const styles = commodities.flatMap((c) => ["-c", c === "" ? "1.000000000000000000" : `1.000000000000000000 ${c}`]);
  const second = await runHledgerText(paths, ["prices", "--color=n", ...styles]);
  if (second.exitCode !== 0) return { ok: false, message: second.stderr.split("\n")[0] ?? "" };
  const rows = decodePrices(second.stdout);
  if (rows.length !== lines.length) return { ok: false, message: `the second run lists ${rows.length} rows, the first ${lines.length}` };
  return { ok: true, rows };
}

/**
 * Our `P` directives against hledger's, in order: date, commodity, rate commodity and the rate as the second run prints
 * it (digits and places as written; see "what -c run 2 changes"). The file and the line are ours: the file is one we were
 * given and the line holds a `P`. `texts` are the files, in the order of `paths`.
 */
export function diffPrices(theirs: PriceRow[], ours: PriceDirective[], paths: string[], texts: string[]): string | null {
  if (theirs.length !== ours.length) return `length hledger=${theirs.length} ours=${ours.length}`;
  for (const [i, t] of theirs.entries()) {
    const o = ours[i] as PriceDirective;
    const d = firstDiff(t, { date: o.date, commodity: o.commodity, rate: o.rate }, `[${i}]`);
    if (d) return d;
    const text = texts[paths.indexOf(o.file)];
    if (text === undefined) return `[${i}].file: ${o.file} is none of the files given`;
    if (!(text.split("\n")[o.line - 1] ?? "").startsWith("P")) return `[${i}].line: line ${o.line} of ${basename(o.file)} is not a P line`;
  }
  return null;
}

/** `Ledger::prices()` against `hledger prices`, for a journal hledger accepts. */
export async function comparePrices(paths: CasePaths, ours: PriceDirective[]): Promise<Verdict> {
  const ref = await runHledgerPrices(paths);
  if (!ref.ok) return { status: "FAIL", note: `hledger fails (${ref.message}) where plain print passes` };
  const diff = diffPrices(ref.rows, ours, ...priceFiles(paths));
  return diff ? { status: "FAIL", note: diff } : { status: "PASS", note: "" };
}

/** The files a `P` line of ours can be in, as `diffPrices` takes them: their names and texts. */
function priceFiles(paths: CasePaths): [names: string[], texts: string[]] {
  const files = layoutOf(paths).reference;
  return [files.map((f) => f.name), files.map((f) => f.text)];
}

// ───────────── --cost and --value ─────────────
/** A `--value=DATE,COMMODITY` question. */
export type Query = { date: string; commodity: string };

/**
 * Compare `hledger print -O json ...extra` with what our wasm answers through `call`, for a journal hledger
 * accepts. An error of ours that says "not supported yet" is a SKIP (a refusal; see the Gaps of spec/hledger/cost.md and
 * value-arithmetic.md); any other error, or a hledger failure, is a FAIL.
 */
async function compareDerived(
  paths: CasePaths,
  extra: string[],
  call: (ledger: ReturnType<typeof wasm.load>) => string,
  ignorePlaces: boolean,
): Promise<Verdict> {
  const ref = await runHledger(paths, extra);
  if (!ref.ok) return { status: "FAIL", note: `hledger fails (${ref.message}) where plain print passes` };
  const ours = runOursQuery(paths, call);
  if ("thrown" in ours) return { status: "FAIL", note: `wasm threw: ${ours.thrown}` };
  if ("refused" in ours) {
    const { code, details, message } = ours.refused;
    if (code === "unsupported-syntax") return { status: "SKIP", note: `unsupported: ${details.construct ?? "?"}` };
    return { status: "FAIL", note: `ours returns ${code} (${message}), hledger accepts` };
  }
  const diff = diffTransactions(ref.transactions, ours.answer, ignorePlaces, layoutOf(paths).name);
  return diff ? { status: "FAIL", note: diff } : { status: "PASS", note: "" };
}

/** `--cost`: `Ledger::at_cost()` against `hledger print --cost`. Only for a journal hledger accepts. */
export const compareCost = (paths: string[], ignorePlaces = false): Promise<Verdict> =>
  compareDerived(paths, ["--cost"], (ledger) => ledger.atCost(), ignorePlaces);

/** `--value=DATE,COMMODITY`: `Ledger::value(date, commodity)` against `hledger print --value=DATE,COMMODITY`. */
export const compareValue = (paths: string[], { date, commodity }: Query, ignorePlaces = false): Promise<Verdict> =>
  compareDerived(paths, [`--value=${date},${commodity}`], (ledger) => ledger.value(date, commodity), ignorePlaces);

const isoDate = (t: number): string => new Date(t).toISOString().slice(0, 10);
const DAY = 86_400_000;

/** The `P` lines of some journal texts: date (`YYYY-MM-DD`), the commodity priced and the commodity of the price. */
export function priceLines(texts: string[]): { date: string; from: string; to: string }[] {
  const found: { date: string; from: string; to: string }[] = [];
  const line = /^P\s*(\d{4})([-/.])(\d{1,2})\2(\d{1,2})\s+(?:\d{1,2}:\d{2}(?::\d{2})?\s+)?("[^"]*"|[^\s\d"-]\S*)\s+(.*)$/;
  for (const text of texts)
    for (const l of text.split("\n")) {
      const m = line.exec(l);
      if (!m) continue;
      const [, y, , mo, d, from, rest] = m as unknown as string[];
      const date = `${y}-${(mo as string).padStart(2, "0")}-${(d as string).padStart(2, "0")}`;
      // A real date only: `new Date` would roll 02-30 over to March.
      if (isoDate(Date.parse(`${date}T00:00:00Z`)) !== date) continue;
      const to = /"([^"]+)"/.exec(rest as string)?.[1] ?? /[^\d\s.,;+\-"@=]+/.exec(rest as string)?.[0] ?? "";
      found.push({ date, from: (from as string).replace(/^"|"$/g, ""), to });
    }
  return found;
}

/**
 * `--value` questions for journals with `P` lines: one day before the first price date, each distinct price date
 * (at most 6, spread evenly when there are more) and 30 days after the last; in EUR, USD, the commodity of
 * the first price and the first commodity priced. No `P` line, no question.
 */
export function valueQueries(texts: string[]): Query[] {
  const prices = priceLines(texts).filter((p) => p.date >= "1000-01-01" && p.date <= "9998-12-31");
  const dates = [...new Set(prices.map((p) => p.date))].sort();
  const [first, last] = [dates[0], dates[dates.length - 1]];
  if (first === undefined || last === undefined) return [];
  const spread = dates.length <= 6 ? dates : Array.from({ length: 6 }, (_, i) => dates[Math.floor((i * (dates.length - 1)) / 5)] as string);
  const at = (date: string, days: number) => isoDate(Date.parse(`${date}T00:00:00Z`) + days * DAY);
  const when = [...new Set([at(first, -1), ...spread, at(last, 30)])];
  const [firstPrice] = prices;
  const targets = [...new Set(["EUR", "USD", firstPrice?.to ?? "", firstPrice?.from ?? ""])].filter((c) => c !== "");
  return when.flatMap((date) => targets.map((commodity) => ({ date, commodity })));
}

// ───────────── holdings ─────────────
/** A `holdings()` question: values at `commodity`; `end` is `-e` (exclusive), null for none. */
export type HoldingQuestion = { end: string | null; commodity: string };

/** What our `holdings()` gives (crates/ledgermill/src/model.rs; JSON field names are the Rust ones). */
export type Holding = {
  account: string;
  commodity: string;
  units: string;
  cost: Quantity[];
  value: Quantity[];
  cost_value: Quantity[];
};

/** An exact decimal: `-12.50` is mantissa -1250, 2 places. */
type Dec = { m: bigint; p: number };

/** An exact decimal from its text, an exponent (`1E-7`) included: bean-query prints some numbers that way. */
function parseDecimal(text: string): Dec {
  const m = /^(-?)(\d+)(?:\.(\d+))?(?:[eE]([+-]?\d+))?$/.exec(text);
  if (!m) throw new Error(`not a decimal: ${text}`);
  const fraction = m[3] ?? "";
  const places = fraction.length - Number(m[4] ?? 0);
  const mantissa = BigInt(`${m[1]}${m[2]}${fraction}`);
  return places >= 0 ? { m: mantissa, p: places } : { m: mantissa * 10n ** BigInt(-places), p: 0 };
}

/** The sum of exact decimals as a string without trailing zeros (`0` for zero): numbers compared by value. */
export function decimalSum(parts: Dec[]): string {
  const places = Math.max(0, ...parts.map((d) => d.p));
  let sum = 0n;
  for (const d of parts) sum += d.m * 10n ** BigInt(places - d.p);
  let text = decimalString(sum, places);
  if (places > 0) text = text.replace(/\.?0+$/, "");
  return text === "-0" ? "0" : text;
}

/** `Amounts of hledger's balance -O json` per account and commodity, added up whatever their costs; zero sums left out. */
export function decodeBalance(json: string): Map<string, Map<string, string>> {
  const exact = json.replace(/"decimalMantissa":\s*([-+\d.eE]+)/g, '"decimalMantissa":"$1"');
  const [rows] = JSON.parse(exact) as [J[], J];
  const out = new Map<string, Map<string, string>>();
  for (const row of rows) {
    const parts = new Map<string, Dec[]>();
    for (const a of row[3] as J[]) {
      const list = parts.get(a.acommodity) ?? [];
      list.push({ m: exactInteger(a.aquantity.decimalMantissa), p: a.aquantity.decimalPlaces });
      parts.set(a.acommodity, list);
    }
    const sums = new Map<string, string>();
    for (const [commodity, list] of parts) {
      const sum = decimalSum(list);
      if (sum !== "0") sums.set(commodity, sum);
    }
    if (sums.size > 0) out.set(row[0] as string, sums);
  }
  return out;
}

/** The commodity of each name of a `cur:` pattern that matches it and only it: regex characters escaped, anchored. */
export const currencyQuery = (commodity: string): string => `cur:^${commodity.replace(/[\\.^$|?*+()[\]{}]/g, "\\$&")}$`;

/** One side of a holdings comparison: the four positions of an (account, commodity), as sorted `COMMODITY QUANTITY` lists. */
export type HoldingRow = { units: string; cost: string[]; value: string[]; costValue: string[] };

const sortedLines = (m: Map<string, string> | undefined): string[] =>
  [...(m ?? [])].map(([commodity, quantity]) => `${commodity}\0${quantity}`).sort();

const emptyRow = (): HoldingRow => ({ units: "0", cost: [], value: [], costValue: [] });
const rowKey = (account: string, commodity: string): string => `${account}\0${commodity}`;
const isEmptyRow = (r: HoldingRow): boolean => r.units === "0" && !r.cost.length && !r.value.length && !r.costValue.length;

/** Our holdings as rows: quantities by value, exact zeros left out (the reference has no row for them). */
export function oursAsRows(holdings: Holding[]): Map<string, HoldingRow> {
  const lines = (list: Quantity[]) =>
    list
      .map((q) => ({ commodity: q.commodity, quantity: decimalSum([parseDecimal(q.quantity)]) }))
      .filter((q) => q.quantity !== "0")
      .map((q) => `${q.commodity}\0${q.quantity}`)
      .sort();
  const rows = new Map<string, HoldingRow>();
  for (const h of holdings) {
    const row = {
      units: decimalSum([parseDecimal(h.units)]),
      cost: lines(h.cost),
      value: lines(h.value),
      costValue: lines(h.cost_value),
    };
    if (!isEmptyRow(row)) rows.set(rowKey(h.account, h.commodity), row);
  }
  return rows;
}

const shown = (lines: string[]): string => (lines.length ? lines.map((l) => l.replace("\0", " ")).join(", ") : "-");

/** The first difference between the reference's rows and ours (`ACCOUNT [COMMODITY] field: hledger=… ours=…`), or null. */
export function diffHoldingRows(theirs: Map<string, HoldingRow>, ours: Map<string, HoldingRow>, reference = "hledger"): string | null {
  for (const key of [...new Set([...theirs.keys(), ...ours.keys()])].sort()) {
    const [a, b] = [theirs.get(key) ?? emptyRow(), ours.get(key) ?? emptyRow()];
    const [account, commodity] = key.split("\0");
    const at = `${account} [${commodity}]`;
    if (a.units !== b.units) return `${at} units: ${reference}=${a.units} ours=${b.units}`;
    for (const [field, x, y] of [
      ["cost", a.cost, b.cost],
      ["value", a.value, b.value],
      ["costValue", a.costValue, b.costValue],
    ] as const)
      if (x.join("\n") !== y.join("\n")) return `${at} ${field}: ${reference}=${shown(x)} ours=${shown(y)}`;
  }
  return null;
}

const codePoints = (s: string): number[] => Array.from(s, (c) => c.codePointAt(0) as number);
function compareCodePoints(a: string, b: string): number {
  const [x, y] = [codePoints(a), codePoints(b)];
  for (let i = 0; i < Math.min(x.length, y.length); i++) if (x[i] !== y[i]) return (x[i] as number) - (y[i] as number);
  return x.length - y.length;
}

/** The order `holdings()` promises: the account's `:`-separated names by code point, then the commodity by code point. */
export function holdingsInOrder(holdings: Holding[]): string | null {
  const before = (a: Holding, b: Holding): number => {
    const [x, y] = [a.account.split(":"), b.account.split(":")];
    for (let i = 0; i < Math.min(x.length, y.length); i++) {
      const c = compareCodePoints(x[i] as string, y[i] as string);
      if (c !== 0) return c;
    }
    return x.length - y.length || compareCodePoints(a.commodity, b.commodity);
  };
  for (let i = 1; i < holdings.length; i++) {
    const [a, b] = [holdings[i - 1] as Holding, holdings[i] as Holding];
    if (before(a, b) >= 0) return `order: ${a.account} [${a.commodity}] comes before ${b.account} [${b.commodity}]`;
  }
  return null;
}

/** Today's date on this machine, which is hledger's clock. */
export function localToday(now = new Date()): string {
  const two = (n: number) => String(n).padStart(2, "0");
  return `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
}

/** hledger runs of one journal, kept: the units and the `--cost` runs do not depend on the valuation commodity. */
export type RunCache = Map<string, Promise<string>>;

async function cached(cache: RunCache, paths: string[], args: string[]): Promise<string> {
  const key = args.join("\0");
  let run = cache.get(key);
  if (!run) {
    run = runHledgerText(paths, args).then((r) => {
      if (r.exitCode !== 0) throw new Error(`hledger ${args.join(" ")} fails: ${r.stderr.split("\n")[0]}`);
      return r.stdout;
    });
    cache.set(key, run);
  }
  return run;
}

/** Every commodity of a journal, as `hledger commodities` lists them (names without quotes). */
async function journalCommodities(paths: string[], cache: RunCache): Promise<string[]> {
  return (await cached(cache, paths, ["commodities"])).split("\n").filter((l) => l !== "").map(unquote);
}

/** Two different commodities that one `cur:` pattern matches: it is case-insensitive, so `X` also finds `x`. */
const foldsTogether = (a: string, b: string): boolean => a !== b && (a.toLowerCase() === b.toLowerCase() || a.toUpperCase() === b.toUpperCase());

type Holdings = { holdings: Holding[] } | { refused: Finding } | { thrown: string };

function runOursHoldings(paths: string[], query: { commodity: string; end: string | null; today: string }): Holdings {
  const answer = runOursQuery<Holding[]>(paths, (ledger) => ledger.holdings(JSON.stringify(query)));
  return "answer" in answer ? { holdings: answer.answer } : answer;
}

/**
 * `Ledger::holdings()` against `hledger balance --layout=tidy -O json --real` (spec/hledger/holdings.md): the units
 * of every account, then for each commodity C that is held, `--cost`, `--value=end,V` and both, with `cur:^C$`.
 * Units and positions by value. A commodity whose `cur:` pattern also matches another (`X`, `x`) cannot be asked
 * alone: the rows of the other commodities are compared, and the verdict is a SKIP if they agree.
 */
export async function compareHoldings(paths: string[], q: HoldingQuestion, cache: RunCache, today = localToday()): Promise<Verdict> {
  const ours = runOursHoldings(paths, { commodity: q.commodity, end: q.end, today });
  if ("thrown" in ours) return { status: "FAIL", note: `wasm threw: ${ours.thrown}` };
  if ("refused" in ours) {
    const { code, details, message } = ours.refused;
    if (code === "unsupported-syntax") return { status: "SKIP", note: `unsupported: ${details.construct ?? "?"}` };
    return { status: "FAIL", note: `ours returns ${code} (${message}), hledger accepts` };
  }
  const order = holdingsInOrder(ours.holdings);
  if (order) return { status: "FAIL", note: order };
  try {
    const { rows: theirs, skipped } = await hledgerHoldingRows(paths, q, cache, ours.holdings.map((h) => h.commodity));
    const mine = oursAsRows(ours.holdings.filter((h) => !skipped.has(h.commodity)));
    const diff = diffHoldingRows(theirs, mine);
    if (diff) return { status: "FAIL", note: diff };
    return skipped.size ? { status: "SKIP", note: `cur: cannot tell ${[...skipped].join(", ")} from another commodity` } : { status: "PASS", note: "" };
  } catch (error) {
    return { status: "FAIL", note: String(error instanceof Error ? error.message : error) };
  }
}

/**
 * What hledger says for a holdings question about `paths`, as rows (see `compareHoldings`): the units of every account, and
 * for each commodity of `asked` or held, the `--cost`, `--value` and both runs. `skipped` are the commodities whose `cur:`
 * pattern also matches another one: their rows are left out. `narrow`: ask only for the commodities the journal has (a set
 * of several ledgers passes the commodities of all of them).
 */
async function hledgerHoldingRows(
  paths: string[],
  q: HoldingQuestion,
  cache: RunCache,
  asked: string[],
  narrow = false,
): Promise<{ rows: Map<string, HoldingRow>; skipped: Set<string> }> {
  const base = ["balance", "--layout=tidy", "-O", "json", "--real", "-E", ...(q.end ? ["-e", q.end] : [])];
  const units = decodeBalance(await cached(cache, paths, base));
  const all = await journalCommodities(paths, cache);
  const held = [...units.values()].flatMap((m) => [...m.keys()]);
  const commodities = new Set([...asked.filter((c) => !narrow || all.includes(c)), ...held]);
  const skipped = new Set([...asked, ...held].filter((c) => all.some((other) => foldsTogether(c, other))));
  const theirs = new Map<string, HoldingRow>();
  const at = (account: string, commodity: string): HoldingRow => {
    const key = rowKey(account, commodity);
    return theirs.get(key) ?? (theirs.set(key, emptyRow()), theirs.get(key) as HoldingRow);
  };
  for (const [account, sums] of units)
    for (const [commodity, sum] of sums) if (!skipped.has(commodity)) at(account, commodity).units = sum;
  const value = `--value=end,${q.commodity}`;
  for (const commodity of commodities) {
    if (skipped.has(commodity)) continue;
    const cur = currencyQuery(commodity);
    const runs = [
      ["cost", ["--cost"]],
      ["value", [value]],
      ["costValue", ["--cost", value]],
    ] as const;
    for (const [field, options] of runs)
      for (const [account, sums] of decodeBalance(await cached(cache, paths, [...base, ...options, cur])))
        at(account, commodity)[field] = sortedLines(sums);
  }
  for (const [key, row] of theirs) if (isEmptyRow(row)) theirs.delete(key);
  return { rows: theirs, skipped };
}

/** The dates of the transactions of some journal texts (`YYYY-MM-DD`, real dates only), sorted. */
function transactionDates(texts: string[]): string[] {
  const dates: string[] = [];
  for (const text of texts)
    for (const l of text.split("\n")) {
      const m = /^(\d{4})([-/.])(\d{1,2})\2(\d{1,2})(?=[\s=*!]|$)/.exec(l);
      if (!m) continue;
      const date = `${m[1]}-${(m[3] as string).padStart(2, "0")}-${(m[4] as string).padStart(2, "0")}`;
      if (date >= "1000-01-01" && date <= "9998-12-31" && isoDate(Date.parse(`${date}T00:00:00Z`)) === date) dates.push(date);
    }
  return dates.sort();
}

/**
 * The holdings questions for a journal: no `end` and up to three end dates around its `P` lines (the first
 * `--value` date, the middle one and the last), valued in EUR, USD and the first commodity priced. With no `P` line:
 * no `end` and the day after its middle transaction, in EUR.
 */
export function holdingQuestions(texts: string[]): HoldingQuestion[] {
  const values = valueQueries(texts);
  if (values.length === 0) {
    const dates = transactionDates(texts);
    const middle = dates[Math.floor(dates.length / 2)];
    const ends = middle === undefined ? [null] : [null, isoDate(Date.parse(`${middle}T00:00:00Z`) + DAY)];
    return ends.map((end) => ({ end, commodity: "EUR" }));
  }
  const dates = [...new Set(values.map((v) => v.date))];
  const ends = [...new Set([dates[0], dates[Math.floor(dates.length / 2)], dates[dates.length - 1]])] as string[];
  const [first] = priceLines(texts);
  const commodities = [...new Set(["EUR", "USD", first?.from ?? ""])].filter((c) => c !== "");
  return [null, ...ends].flatMap((end) => commodities.map((commodity) => ({ end, commodity })));
}

// ───────────── Plainledger's own holdings reads ─────────────
const VALUATION_ALIASES: Record<string, string[]> = { EUR: ["EUR", "€"], USD: ["USD", "$", "US$"] };
const isValuationAlias = (commodity: string, valuation: string): boolean =>
  (VALUATION_ALIASES[valuation.toUpperCase()] ?? [valuation]).some((a) => a.toUpperCase() === commodity.trim().toUpperCase());
const startsWithPrefix = (account: string, prefixes: string[]): boolean =>
  prefixes.some((p) => account.toLowerCase().startsWith(p.toLowerCase()));

/** One row of the tidy CSV as Plainledger reads it: commodity, the number, and the places the CSV wrote. */
type CsvRow = { account: string; commodity: string; value: number; places: number };

function csvBalanceRows(text: string): CsvRow[] {
  const [header, ...rows] = decodeCsv(text);
  if (!header) return [];
  const [iAccount, iCommodity, iValue] = ["account", "commodity", "value"].map((h) => header.indexOf(h)) as [number, number, number];
  return rows
    .filter((r) => r.length > iValue)
    .map((r) => {
      const value = (r[iValue] as string).trim().replace(",", ".");
      return { account: (r[iAccount] as string).trim(), commodity: (r[iCommodity] as string).trim(), value: Number(value), places: value.split(".")[1]?.length ?? 0 };
    });
}

/** What Plainledger makes of each (account, C): cost basis and market value in V, null as it does. */
type Figures = Map<string, { costBasis: number | null; marketValue: number | null; slack: number }>;

/**
 * Plainledger's reads (packages/ledger-domain/src/holdings/hledgerHoldings.ts): the units run, then for each held
 * commodity `balance --layout=tidy -O csv -- PREFIXES cur:C` with `--cost`, `--cost --value=end,V` and `--value=end,V`;
 * `real` adds `--real` to those three (Plainledger's units run has it already). Accounts with a space are left out:
 * Plainledger looks them up by their first word, which is its own quirk.
 */
async function plainledgerFigures(paths: string[], prefixes: string[], valuation: string, real: boolean, cache: RunCache): Promise<Figures> {
  const run = (args: string[]) => cached(cache, paths, ["balance", "--layout=tidy", "-O", "csv", ...args]);
  const held = new Set<string>();
  for (const r of csvBalanceRows(await run(["--real"])))
    if (r.commodity && startsWithPrefix(r.account, prefixes) && !isValuationAlias(r.commodity, valuation) && !/\s/.test(r.account) && Math.abs(r.value) > 1e-8)
      held.add(rowKey(r.account, r.commodity));
  const figures: Figures = new Map();
  for (const commodity of new Set([...held].map((k) => k.split("\0")[1] as string))) {
    const flags = real ? ["--real"] : [];
    const query = ["--", ...prefixes, `cur:${commodity}`];
    const sums = (rows: CsvRow[]) => {
      const byAccount = new Map<string, { value: number; slack: number }>();
      for (const r of rows)
        if (r.commodity && isValuationAlias(r.commodity, valuation) && Number.isFinite(r.value)) {
          const so_far = byAccount.get(r.account) ?? { value: 0, slack: 0 };
          byAccount.set(r.account, { value: so_far.value + r.value, slack: so_far.slack + 0.5 * 10 ** -r.places });
        }
      return byAccount;
    };
    const rawCost = csvBalanceRows(await run([...flags, "--cost", ...query]));
    const costBasis = sums(csvBalanceRows(await run([...flags, "--cost", `--value=end,${valuation}`, ...query])));
    const market = sums(csvBalanceRows(await run([...flags, `--value=end,${valuation}`, ...query])));
    for (const key of held) {
      const [account, c] = key.split("\0") as [string, string];
      if (c !== commodity) continue;
      const missingCost = rawCost.some((r) => r.account === account && r.commodity.toUpperCase() === c.toUpperCase() && Math.abs(r.value) > 1e-8);
      const cb = costBasis.get(account);
      const mv = market.get(account);
      figures.set(key, { costBasis: missingCost || !cb ? null : cb.value, marketValue: mv ? mv.value : null, slack: (cb?.slack ?? 0) + (mv?.slack ?? 0) });
    }
  }
  return figures;
}

/** The same figures from our holdings, filtered as Plainledger filters: tracked prefix, not V, not an exact zero. */
function figuresFromOurs(holdings: Holding[], prefixes: string[], valuation: string): Figures {
  const inValuation = (list: Quantity[]): number | null => {
    const mine = list.filter((q) => isValuationAlias(q.commodity, valuation));
    return mine.length ? mine.reduce((n, q) => n + Number(q.quantity), 0) : null;
  };
  const figures: Figures = new Map();
  for (const h of holdings) {
    if (!h.commodity || !startsWithPrefix(h.account, prefixes) || isValuationAlias(h.commodity, valuation) || /\s/.test(h.account)) continue;
    if (Math.abs(Number(h.units)) <= 1e-8) continue;
    const missingCost = h.cost.some((q) => q.commodity.toUpperCase() === h.commodity.toUpperCase() && Math.abs(Number(q.quantity)) > 1e-8);
    figures.set(rowKey(h.account, h.commodity), {
      costBasis: missingCost ? null : inValuation(h.cost_value),
      marketValue: inValuation(h.value),
      slack: 0,
    });
  }
  return figures;
}

/** The first difference between Plainledger's figures and ours, or null; the CSV's rounding is allowed for. */
function diffFigures(theirs: Figures, ours: Figures): string | null {
  for (const key of [...new Set([...theirs.keys(), ...ours.keys()])].sort()) {
    const [a, b] = [theirs.get(key), ours.get(key)];
    const at = key.replace("\0", " [") + "]";
    if (!a || !b) return `${at}: held in ${a ? "Plainledger's reads" : "ours"} only`;
    for (const field of ["costBasis", "marketValue"] as const) {
      const [x, y] = [a[field], b[field]];
      const same = x === null || y === null ? x === y : Math.abs(x - y) <= a.slack + 1e-9;
      if (!same) return `${at} ${field}: Plainledger=${x} ours=${y}`;
    }
  }
  return null;
}

/** Plainledger's holdings reads on one journal: V = EUR, prefixes `assets` and `liabilities`, no end. */
export type PlainledgerVerdict = { verdict: Verdict; changes: string | null };

/**
 * Compare Plainledger's figures (the commands it runs, with `--real` added to the per-commodity runs) with ours: it
 * must agree. Then run the commands as Plainledger runs them today (no `--real` there): where the figures differ,
 * `changes` says how. That happens for a virtual posting on a tracked account, which `holdings()` ignores.
 */
export async function comparePlainledger(paths: string[], cache: RunCache): Promise<PlainledgerVerdict> {
  const [prefixes, valuation] = [["assets", "liabilities"], "EUR"];
  const ours = runOursHoldings(paths, { commodity: valuation, end: null, today: localToday() });
  if ("thrown" in ours) return { verdict: { status: "FAIL", note: `wasm threw: ${ours.thrown}` }, changes: null };
  if ("refused" in ours) {
    const { code, details } = ours.refused;
    const status = code === "unsupported-syntax" ? "SKIP" : "FAIL";
    return { verdict: { status, note: `${code} ${details.construct ?? ""}`.trim() }, changes: null };
  }
  try {
    const mine = figuresFromOurs(ours.holdings, prefixes, valuation);
    const real = await plainledgerFigures(paths, prefixes, valuation, true, cache);
    const diff = diffFigures(real, mine);
    if (diff) return { verdict: { status: "FAIL", note: `plainledger: ${diff}` }, changes: null };
    const today = await plainledgerFigures(paths, prefixes, valuation, false, cache);
    return { verdict: { status: "PASS", note: "" }, changes: diffFigures(today, mine) };
  } catch (error) {
    return { verdict: { status: "FAIL", note: `plainledger: ${error instanceof Error ? error.message : error}` }, changes: null };
  }
}

// ───────────── Beancount: prices, cost, value and holdings ─────────────
// The queries Plainledger sends to bean-query (apps/server/lib/beancountQueries.ts, packages/ledger-domain/src/holdings/
// beancountHoldingsQueries.ts), word for word; spec/beancount/price-table.md, convert-rates.md, convert-positions.md,
// cost-of-position.md and holdings.md say what each gives.
const PRICE_QUERY = "SELECT date, currency, number(amount), currency(amount) FROM prices";
/** Not Plainledger's: the file and line of each price entry, in the order of the table, for the line we list. */
const PRICE_LINES_QUERY = "SELECT date, lineno, filename FROM entries WHERE type = 'price'";
const POSTING_COLUMNS = "id, account, posting_flag, number, currency, cost_number, cost_currency, cost_date, cost_label, number(price), currency(price), filename, lineno";
const COST_QUERY = `SELECT ${POSTING_COLUMNS}, number(cost(position)) AS amount, currency(cost(position)) AS commodity FROM postings`;

function convertedQuery(date: string, commodity: string): string {
  const [year, month, day] = date.split("-");
  const converted = `convert(position, "${commodity}", date(${year}, ${month}, ${day}))`;
  return `SELECT ${POSTING_COLUMNS}, number(${converted}) AS amount, currency(${converted}) AS commodity FROM postings`;
}

function unitsQuery(through: string | null): string {
  return `SELECT account, currency, str(sum(units(position))) AS units${through ? ` WHERE date <= ${through}` : ""} GROUP BY account, currency`;
}

function holdingsQuery(commodity: string, through: string | null): string {
  const where = through ? `WHERE date <= ${through}` : "";
  return [
    "SELECT account, currency, str(sum(units(position))) AS units, str(sum(cost(position))) AS cost_basis,",
    `str(sum(convert(cost(position), "${commodity}"))) AS cost_basis_value, str(sum(convert(position, "${commodity}"))) AS market_value`,
    where,
    "GROUP BY account, currency",
  ].join(" ");
}

/**
 * The rows bean-query prints for a query, header left out, padding trimmed. A failure of bean-query, or a Python
 * traceback in its output, is an error without its text: tracebacks are not read (EXPOSURE.md).
 */
async function beanRows(path: string, query: string): Promise<string[][]> {
  const { stdout, stderr, exitCode } = await runBeancountTool("bean-query", ["-f", "csv", path, query]);
  // run-ref.sh takes the traceback's header out, and says so instead (for a dropped warning line too).
  if (exitCode !== 0 || stderr.includes(STRIPPED))
    throw new Error("bean-query failed or printed a traceback (not shown; EXPOSURE.md says what to do)");
  const [, ...rows] = decodeCsv(stdout);
  return rows.filter((r) => r.length > 1).map((r) => r.map((c) => c.trim()));
}

/** Shared queries for the tree runner, whose CSV and diagnostic handling is strict. */
export const beanQueries = {
  entries: ENTRIES_QUERY, postings: POSTINGS_QUERY, flat: FLAT_POSTINGS_QUERY,
  prices: PRICE_QUERY, priceLines: PRICE_LINES_QUERY, cost: COST_QUERY, value: convertedQuery,
  units: unitsQuery, holdings: holdingsQuery,
};

type BeanRuns = Map<string, Promise<string[][]>>;

const beanRowsCached = (runs: BeanRuns, path: string, query: string): Promise<string[][]> => {
  let run = runs.get(query);
  if (!run) runs.set(query, (run = beanRows(path, query)));
  return run;
};

const failed = (error: unknown): Verdict => ({ status: "FAIL", note: String(error instanceof Error ? error.message : error) });

/** `Ledger::prices()` against the prices table, in order, then the file and line of each entry. */
export async function compareBeanPrices(path: string, ours: PriceDirective[], runs: BeanRuns = new Map()): Promise<Verdict> {
  try {
    const rows = await beanRowsCached(runs, path, PRICE_QUERY);
    const lines = await beanRowsCached(runs, path, PRICE_LINES_QUERY);
    if (rows.length !== ours.length) return { status: "FAIL", note: `length bean-query=${rows.length} ours=${ours.length}` };
    for (const [i, row] of rows.entries()) {
      const [mine, line] = [ours[i] as PriceDirective, lines[i] as string[]];
      const [date, commodity, number, quote] = row as [string, string, string, string];
      const theirs = `${date} ${commodity} ${number} ${quote}`;
      const got = `${mine.date} ${mine.commodity} ${mine.rate.quantity} ${mine.rate.commodity}`;
      if (date !== mine.date || commodity !== mine.commodity || quote !== mine.rate.commodity || number !== mine.rate.quantity)
        return { status: "FAIL", note: `[${i}] bean-query=${theirs} ours=${got}` };
      const [lineDate, lineno, filename] = line as [string, string, string];
      if (lineDate !== mine.date || Number(lineno) !== mine.line || basename(filename) !== basename(mine.file))
        return { status: "FAIL", note: `[${i}] entry bean-query=${lineDate} ${basename(filename)}:${lineno} ours=${mine.date} ${basename(mine.file)}:${mine.line}` };
    }
    return { status: "PASS", note: "" };
  } catch (error) {
    return failed(error);
  }
}

/**
 * One amount per posting of `after` against the `amount` and `commodity` columns (the last two) of a postings query
 * that starts with POSTING_COLUMNS, row by row. `before` are the postings as booked: the account, units and commodity
 * columns must agree with them, so that a row cannot be matched to the wrong posting.
 */
export function diffPostingAmounts(rows: string[][], before: Transaction[], after: Transaction[]): string | null {
  const [was, now] = [before.flatMap((t) => t.postings), after.flatMap((t) => t.postings)];
  if (rows.length !== was.length || rows.length !== now.length) return `length bean-query=${rows.length} ours=${now.length} (booked ${was.length})`;
  for (const [i, row] of rows.entries()) {
    const [p, q] = [was[i] as Posting, now[i] as Posting];
    const [account, number, currency, amount, commodity, lineno] = [row[1], row[3], row[4], row[row.length - 2], row[row.length - 1], row[row.length - 3]] as string[];
    const a = q.amounts[0] as Amount;
    const unit = p.amounts[0] as Amount;
    if (account !== p.account || number !== unit.quantity || currency !== unit.commodity)
      return `[${i}] posting bean-query=${account} ${number} ${currency} ours=${p.account} ${unit.quantity} ${unit.commodity}`;
    if (amount !== a.quantity || commodity !== a.commodity)
      return `[${i}] ${account} ${number} ${currency} (line ${lineno}): bean-query=${amount} ${commodity} ours=${a.quantity} ${a.commodity}`;
  }
  return null;
}

/** An answer of ours that is a refusal is a SKIP when it says "not supported", else a FAIL; a crash is a FAIL. */
function refusal(ours: { refused: Finding } | { thrown: string }, reference = "bean-query"): Verdict {
  if ("thrown" in ours) return { status: "FAIL", note: `wasm threw: ${ours.thrown}` };
  const { code, details, message } = ours.refused;
  if (code === "unsupported-syntax") return { status: "SKIP", note: `unsupported: ${details.construct ?? "?"}` };
  return { status: "FAIL", note: `ours returns ${code} (${message}), ${reference} accepts` };
}

/** `Ledger::at_cost()` against the cost query. */
export async function compareBeanCost(path: string, booked: Transaction[], runs: BeanRuns = new Map()): Promise<Verdict> {
  const ours = runOursQuery([path], (ledger) => ledger.atCost());
  if (!("answer" in ours)) return refusal(ours);
  return compareBeanAnswer(path, COST_QUERY, booked, ours.answer, runs);
}

/** One of ours (`at_cost()` or `value()` for the ledger of `path`) against the rows `query` prints, posting by posting. */
async function compareBeanAnswer(
  path: string,
  query: string,
  booked: Transaction[],
  answer: Transaction[],
  runs: BeanRuns,
): Promise<Verdict> {
  try {
    const diff = diffPostingAmounts(await beanRowsCached(runs, path, query), booked, answer);
    return diff ? { status: "FAIL", note: diff } : { status: "PASS", note: "" };
  } catch (error) {
    return failed(error);
  }
}

/** `Ledger::value(date, commodity)` against the value query on that date. */
export async function compareBeanValue(
  path: string,
  booked: Transaction[],
  { date, commodity }: Query,
  runs: BeanRuns = new Map(),
): Promise<Verdict> {
  const ours = runOursQuery([path], (ledger) => ledger.value(date, commodity));
  if (!("answer" in ours)) return refusal(ours);
  return compareBeanAnswer(path, convertedQuery(date, commodity), booked, ours.answer, runs);
}

/** The amounts of a cell of the holdings queries, `(35 USD,20 EUR,3 CHF)` or `()`, as `COMMODITY\0NUMBER` lines in code point order. */
export function decodeCell(cell: string): string[] {
  const inner = /^\((.*)\)$/s.exec(cell.trim())?.[1];
  if (inner === undefined) throw new Error(`not a cell: ${cell}`);
  return inner
    .split(",")
    .map((s) => s.trim())
    .filter((s) => s !== "")
    .map((s) => {
      const [number, commodity, ...rest] = s.split(" ");
      if (number === undefined || commodity === undefined || rest.length > 0) throw new Error(`not an amount: ${s}`);
      return `${commodity}\0${number}`;
    })
    .sort();
}

/** The units of a cell: its number (`0` for an empty cell). A cell of units holds at most the commodity of its row. */
const cellUnits = (cell: string): string => decodeCell(cell)[0]?.split("\0")[1] ?? "0";

/** Our holdings as rows, exact: the strings as given, a row with nothing in it left out (the reference lists a `()` row). */
export function oursAsExactRows(holdings: Holding[]): Map<string, HoldingRow> {
  const lines = (list: Quantity[]) => list.map((q) => `${q.commodity}\0${q.quantity}`).sort();
  const rows = new Map<string, HoldingRow>();
  for (const h of holdings) {
    const row = { units: h.units, cost: lines(h.cost), value: lines(h.value), costValue: lines(h.cost_value) };
    if (!isEmptyRow(row)) rows.set(rowKey(h.account, h.commodity), row);
  }
  return rows;
}

/** A question for the Beancount holdings: `through` is Plainledger's `asOfDate` (inclusive), null for none. */
export type BeanHoldingQuestion = { through: string | null; commodity: string };

export const nextDay = (date: string): string => isoDate(Date.parse(`${date}T00:00:00Z`) + DAY);
const previousDay = (date: string): string => isoDate(Date.parse(`${date}T00:00:00Z`) - DAY);

/**
 * `Ledger::holdings()` against the units query and the holdings query: `end` is the day after `through` (the
 * date filter is inclusive there, exclusive here). Every cell exactly, places included; the order of the amounts
 * inside a cell is not compared (spec/beancount/holdings.md). A row bean-query lists with nothing in it counts as
 * absent, as ours may leave it out.
 */
export async function compareBeanHoldings(path: string, q: BeanHoldingQuestion, runs: BeanRuns = new Map()): Promise<Verdict> {
  const query = { commodity: q.commodity, end: q.through ? nextDay(q.through) : null, today: localToday() };
  const ours = runOursHoldings([path], query);
  if (!("holdings" in ours)) return refusal(ours);
  const order = holdingsInOrder(ours.holdings);
  if (order) return { status: "FAIL", note: order };
  try {
    const diff = diffHoldingRows(await beanHoldingRows(path, q, runs), oursAsExactRows(ours.holdings), "bean-query");
    return diff ? { status: "FAIL", note: diff } : { status: "PASS", note: "" };
  } catch (error) {
    return failed(error);
  }
}

/** What the units query and the holdings query print, as rows, exactly; they must agree on the units. A row with nothing in it is left out. */
function beanHoldingRows(path: string, q: BeanHoldingQuestion, runs: BeanRuns): Promise<Map<string, HoldingRow>> {
  return projectBeanHoldings(q, (query) => beanRowsCached(runs, path, query));
}

/** Project the two holdings queries; strict readers require a row of each query for every key. */
export async function projectBeanHoldings(q: BeanHoldingQuestion, read: (query: string) => Promise<string[][]>, strict = false): Promise<Map<string, HoldingRow>> {
  const theirs = new Map<string, HoldingRow>();
  const units = new Map<string, string>();
  for (const [account, currency, cell] of await read(unitsQuery(q.through))) {
    const key = rowKey(account as string, currency as string);
    if (strict && units.has(key)) throw new Error(`duplicate units row: ${account} [${currency}]`);
    units.set(key, cellUnits(cell as string));
  }
  for (const row of await read(holdingsQuery(q.commodity, q.through))) {
    const [account, currency, unitsCell, cost, costValue, value] = row as [string, string, string, string, string, string];
    const key = rowKey(account, currency);
    if (units.get(key) !== cellUnits(unitsCell)) throw new Error(`${account} [${currency}] units: the two queries disagree`);
    if (strict) units.delete(key);
    const mine = { units: cellUnits(unitsCell), cost: decodeCell(cost), value: decodeCell(value), costValue: decodeCell(costValue) };
    if (!isEmptyRow(mine)) theirs.set(key, mine);
  }
  if (strict && units.size) throw new Error(`units rows missing from holdings: ${[...units.keys()].join(", ")}`);
  return theirs;
}

/**
 * The `--value` questions for a Beancount journal, from the price table bean-query lists: one day before the first
 * price date, each distinct date (six at most, spread evenly), 30 days after the last; in EUR, USD and the
 * commodities of the first price. With no price, the middle transaction's date in EUR and USD.
 */
export function beanValueQueries(priceDates: string[], firstPrice: { from: string; to: string } | null, transactions: Transaction[]): Query[] {
  const dates = [...new Set(priceDates)].sort();
  const [first, last] = [dates[0], dates[dates.length - 1]];
  const targets = [...new Set(["EUR", "USD", firstPrice?.to ?? "", firstPrice?.from ?? ""])].filter((c) => c !== "");
  let when: string[];
  if (first === undefined || last === undefined) {
    const middle = transactions[Math.floor(transactions.length / 2)]?.date;
    when = middle === undefined ? [] : [middle];
  } else {
    const spread = dates.length <= 6 ? dates : Array.from({ length: 6 }, (_, i) => dates[Math.floor((i * (dates.length - 1)) / 5)] as string);
    const at = (date: string, days: number) => isoDate(Date.parse(`${date}T00:00:00Z`) + days * DAY);
    when = [...new Set([at(first, -1), ...spread, at(last, 30)])];
  }
  return when.filter((d) => d >= "1000-01-01" && d <= "9998-12-31").flatMap((date) => targets.map((commodity) => ({ date, commodity })));
}

/** The holdings questions: no date, and the first, middle and last of the value dates, in the same commodities as the value questions. */
export function beanHoldingQuestions(values: Query[]): BeanHoldingQuestion[] {
  const dates = [...new Set(values.map((v) => v.date))].sort();
  const through = [null, ...new Set([dates[0], dates[Math.floor(dates.length / 2)], dates[dates.length - 1]].filter((d): d is string => d !== undefined))];
  const commodities = [...new Set(values.map((v) => v.commodity))];
  return through.flatMap((t) => (commodities.length ? commodities : ["EUR"]).map((commodity) => ({ through: t, commodity })));
}

/** Everything compared for one Beancount journal that bean-check accepts and whose transactions we list as it does. */
export async function compareBeancountReads(
  path: string,
  ours: Loaded,
  raw: Verdict,
  asked: { queries?: Query[]; holdings?: boolean | HoldingQuestion[] } = {},
): Promise<Comparison> {
  const runs: BeanRuns = new Map();
  const prices = await compareBeanPrices(path, ours.prices, runs);
  const cost = await compareBeanCost(path, ours.transactions, runs);
  let priceRows: string[][] = [];
  try {
    priceRows = await beanRowsCached(runs, path, PRICE_QUERY);
  } catch {
    // the prices verdict already says so
  }
  const [firstRow] = priceRows;
  const questions =
    asked.queries ??
    beanValueQueries(
      priceRows.map((r) => r[0] as string),
      firstRow ? { from: firstRow[1] as string, to: firstRow[3] as string } : null,
      ours.transactions,
    );
  const values: Comparison["values"] = [];
  for (const query of questions) values.push({ query, verdict: await compareBeanValue(path, ours.transactions, query, runs) });
  const held: Comparison["beanHoldings"] = [];
  // Given questions have an exclusive `end` (hledger's `-e`): the date filter of the query is the day before.
  const given = Array.isArray(asked.holdings)
    ? asked.holdings.map((q): BeanHoldingQuestion => ({ through: q.end ? previousDay(q.end) : null, commodity: q.commodity }))
    : null;
  for (const question of given ?? beanHoldingQuestions(questions)) held.push({ question, verdict: await compareBeanHoldings(path, question, runs) });
  return { raw, cost, values, postings: null, prices, holdings: [], beanHoldings: held, plainledger: null, format: "beancount" };
}

/** Every comparison of one case: the raw one, `--cost`, and `--value` for each query. The last two only when the first passes. */
export type Comparison = {
  raw: Verdict;
  cost: Verdict | null;
  values: { query: Query; verdict: Verdict }[];
  postings: Verdict | null;
  prices: Verdict | null;
  holdings: { question: HoldingQuestion; verdict: Verdict }[];
  /** Plainledger's own reads (see `comparePlainledger`), for the cases that ask for them. */
  plainledger: PlainledgerVerdict | null;
  /** Beancount only: the holdings questions, against bean-query's units and holdings queries. */
  beanHoldings?: { question: BeanHoldingQuestion; verdict: Verdict }[];
  /** What `format()` did to the files (`compareFormat`). */
  formatCheck?: FormatCheck | null;
  /** Beancount cases fill `prices`, `cost`, `values` and `beanHoldings`; absent for hledger. */
  format?: "beancount";
  /** A set of several ledgers (`compareMulti`): `holdings` and the rest are the set's. */
  multi?: true;
  /** A Beancount file on its own: whether bean-check accepts it. */
  accepted?: boolean;
};

/**
 * Compare a case raw, then under `--cost`, then under `--value=DATE,COMM` for `queries` (by default the ones
 * `valueQueries` makes from the journals' `P` lines). `holdings` asks the questions `holdingQuestions` makes, or the ones given. The `--cost`, `--value` and holdings comparisons are not run for a Beancount file, for a journal
 * hledger rejects, or when the raw comparison does not pass.
 */
export async function compareAll(
  paths: string[],
  ignorePlaces = false,
  queries?: Query[],
  { plainledger = false, holdings = false }: { plainledger?: boolean; holdings?: boolean | HoldingQuestion[] } = {},
): Promise<Comparison> {
  // Asked here, where every journal is loaded for comparison: the other comparisons read one load, which says nothing if the next
  // one answers otherwise.
  const unstable = unstableFiles(paths);
  if (unstable.length > 0) {
    const raw: Verdict = { status: "FAIL", note: `answers differ between loads: ${unstable.map((m) => `${m}()`).join(", ")}` };
    return { raw, cost: null, values: [], postings: null, prices: null, holdings: [], plainledger: null };
  }
  // A set of several ledgers is compared as a set; each file's format is asked of it alone, in the cases for that file.
  if (isMultiLedger(paths)) return compareMulti(paths, ignorePlaces, queries, holdings);
  // Asked of every case, whatever the other comparisons say: formatting must hold for a journal the reference rejects too.
  const formatCheck = await compareFormat(paths);
  const { verdict: raw, agreed, ours, accepted } = await compareRaw(paths, ignorePlaces);
  if (!agreed || !ours) return { raw, cost: null, values: [], postings: null, prices: null, holdings: [], plainledger: null, formatCheck, accepted };
  const [only] = paths;
  if (only !== undefined && paths.length === 1 && isBeancountPath(only))
    return { ...(await compareBeancountReads(only, ours, raw, { queries, holdings })), formatCheck, accepted };
  const postings = await comparePostings(paths, ours.postings);
  const prices = await comparePrices(paths, ours.prices);
  const cost = await compareCost(paths, ignorePlaces);
  const questions = queries ?? valueQueries(textsOf(paths));
  const values: Comparison["values"] = [];
  for (const query of questions) values.push({ query, verdict: await compareValue(paths, query, ignorePlaces) });
  const cache: RunCache = new Map();
  const held: Comparison["holdings"] = [];
  if (holdings)
    for (const question of holdings === true ? holdingQuestions(textsOf(paths)) : holdings)
      held.push({ question, verdict: await compareHoldings(paths, question, cache) });
  return { raw, cost, values, postings, prices, holdings: held, plainledger: plainledger ? await comparePlainledger(paths, cache) : null, formatCheck };
}

/** The worst verdict, with its note told apart by what was compared. */
export function summarize(c: Comparison): Verdict {
  const parts: { status: Verdict["status"]; note: string }[] = [
    c.raw,
    ...(c.postings ? [{ ...c.postings, note: c.postings.note && `postings: ${c.postings.note}` }] : []),
    ...(c.prices ? [{ ...c.prices, note: c.prices.note && `prices: ${c.prices.note}` }] : []),
    ...(c.formatCheck ? [{ ...c.formatCheck.verdict, note: c.formatCheck.verdict.note && `format: ${c.formatCheck.verdict.note}` }] : []),
    ...(c.cost ? [{ ...c.cost, note: c.cost.note && `cost: ${c.cost.note}` }] : []),
    ...c.values.map(({ query, verdict }) => ({
      ...verdict,
      note: verdict.note && `value=${query.date},${query.commodity}: ${verdict.note}`,
    })),
    ...c.holdings.map(({ question, verdict }) => ({
      ...verdict,
      note: verdict.note && `holdings end=${question.end ?? "-"} in ${question.commodity}: ${verdict.note}`,
    })),
    ...(c.beanHoldings ?? []).map(({ question, verdict }) => ({
      ...verdict,
      note: verdict.note && `holdings through=${question.through ?? "-"} in ${question.commodity}: ${verdict.note}`,
    })),
    ...(c.plainledger ? [c.plainledger.verdict] : []),
  ];
  for (const status of ["FAIL", "SKIP"] as const) {
    const hit = parts.find((p) => p.status === status);
    if (hit) return { status, note: hit.note };
  }
  return { status: "PASS", note: c.raw.note };
}

// ───────────── several ledgers ─────────────
// A set of several files (spec/beancount/several-files.md): all the Beancount files together are one ledger and all the hledger files
// together are one. The reference runs per ledger (the Beancount one through a root that includes the files), and its results are merged
// here by the rule of the note: this is the harness's own small implementation of it, never a call of the engine. Ours is the whole set
// loaded at once.

/** A ledger of a set: all the Beancount files, or all the hledger files, in the order given. */
export type SetLedger = { format: "hledger" | "beancount"; paths: CasePaths };

/** The ledgers of a manifest, in the order of their first file. */
export function ledgersOf(paths: CasePaths): SetLedger[] {
  const out: SetLedger[] = [];
  const ledgers = new Map<SetLedger["format"], SetLedger>();
  for (const path of paths) {
    const format = isBeancountPath(path) ? "beancount" : "hledger";
    const ledger = ledgers.get(format);
    if (ledger) ledger.paths.push(path);
    else {
      const created: SetLedger = { format, paths: paths.layout ? Object.assign([path], { layout: paths.layout }) : [path] };
      ledgers.set(format, created);
      out.push(created);
    }
  }
  return out;
}

/** A set compared as such: several files with a Beancount one among them. Hledger files alone, and one file, are the single-ledger cases. */
export const isMultiLedger = (paths: string[]): boolean => paths.length > 1 && paths.some(isBeancountPath);

/**
 * The file the Beancount tools read for the Beancount files of a set: the first file, which is the root, then an `include` of each of
 * the others in the order given. The reference applies the options and plugins of the root only, and the first file is what ledgermill
 * takes as the root. One file is its own root. `dir` is the directory to remove when done.
 */
export function beancountRoot(paths: string[]): { root: string; dir: string | null } {
  const [first, ...others] = paths;
  if (first === undefined) throw new Error("no Beancount file");
  if (others.length === 0) return { root: first, dir: null };
  const dir = mkdtempSync(join(tmpdir(), "ledgermill-set-"));
  // The same basename, so that the file's entries are told by name as ours are.
  const root = join(dir, basename(first));
  const text = readFileSync(first, "utf8");
  writeFileSync(root, `${text}${text.endsWith("\n") ? "" : "\n"}${others.map((p) => `include "${resolve(p)}"\n`).join("")}`);
  return { root, dir };
}

/** The position of a file in the manifest: the first path equal to it, else the first with its basename; -1 when none. */
export function manifestIndex(file: string, paths: string[]): number {
  const exact = paths.indexOf(file);
  return exact >= 0 ? exact : paths.findIndex((p) => basename(p) === basename(file));
}

/** What the merge sorts an item by: its date, and the position of its file in the manifest. */
export type MergeKey = { date: string; file: number };
/** Where an item of the merged list comes from: its ledger, and its place in that ledger's list. */
export type Origin = { ledger: number; index: number };

/**
 * The merged order of the lists of several ledgers (each key list in the ledger's own order): a stable sort by date, then
 * by the manifest position of the file; what is left is the ledger's own order.
 */
export function mergeOrder(ledgers: MergeKey[][]): Origin[] {
  const all = ledgers.flatMap((keys, ledger) => keys.map((key, index) => ({ ...key, ledger, index })));
  all.sort((a, b) => (a.date < b.date ? -1 : a.date > b.date ? 1 : a.file - b.file));
  return all.map(({ ledger, index }) => ({ ledger, index }));
}

/** The ledgers' lists put in the merged order. */
export const mergeLists = <T>(lists: T[][], order: Origin[]): T[] => order.map(({ ledger, index }) => (lists[ledger] as T[])[index] as T);

/** Rows in the merged order of a single ledger of several files: by date, then the position of the file, the rest as it was. */
export const inSetOrder = <T>(rows: T[], key: (row: T) => MergeKey): T[] => mergeLists([rows], mergeOrder([rows.map(key)]));

/**
 * `ours` put in the order of the reference's rows, which are given as keys: equal keys are matched in turn. Null when the two are not
 * the same list of keys. The reference lists a ledger of several files by line, ours by file then line.
 */
export function alignTo<T>(ours: T[], keyOf: (item: T) => string, theirs: string[]): T[] | null {
  const waiting = new Map<string, T[]>();
  for (const item of ours) {
    const key = keyOf(item);
    const queue = waiting.get(key);
    if (queue) queue.push(item);
    else waiting.set(key, [item]);
  }
  const out: T[] = [];
  for (const key of theirs) {
    const next = waiting.get(key)?.shift();
    if (next === undefined) return null;
    out.push(next);
  }
  return out.length === ours.length ? out : null;
}

/** The merged list cut back into one list per ledger, each in its own order; null when it is not as long as the order. */
export function splitLists<T>(merged: T[], order: Origin[], ledgers: number): T[][] | null {
  if (merged.length !== order.length) return null;
  const out: T[][] = Array.from({ length: ledgers }, () => []);
  for (const [i, { ledger }] of order.entries()) (out[ledger] as T[]).push(merged[i] as T);
  return out;
}

/** A ledger whose reference rejects it: its message and where its first error is (null when the tool names no position). */
export type SetRejection = { ledger: number; format: SetLedger["format"]; message: string; first: Position | null };

/**
 * The first error a set must have when some ledgers are rejected: that of the rejecting ledger whose error file is first in the
 * manifest, the earlier ledger on a tie. A file that is not in the manifest counts as its ledger's first file. When a rejection
 * names no position and another ledger is rejected too, the rank cannot be told: that rejection is returned, and only "both fail"
 * can be asked of it.
 */
export function expectedFirstError(rejections: SetRejection[], paths: string[], ledgers: SetLedger[]): SetRejection | null {
  const unplaced = rejections.length > 1 ? rejections.find((r) => r.first === null) : undefined;
  if (unplaced) return unplaced;
  const { position } = layoutOf(paths);
  const rank = (r: SetRejection): number => {
    const at = r.first ? position(r.first.file) : -1;
    return at >= 0 ? at : position((ledgers[r.ledger] as SetLedger).paths[0] as string);
  };
  let best: SetRejection | null = null;
  for (const r of rejections) if (best === null || rank(r) < rank(best) || (rank(r) === rank(best) && r.ledger < best.ledger)) best = r;
  return best;
}

const sumLines = (lists: string[][]): string[] => {
  const parts = new Map<string, Dec[]>();
  for (const line of lists.flat()) {
    const [commodity = "", quantity = ""] = line.split("\0");
    parts.set(commodity, [...(parts.get(commodity) ?? []), parseDecimal(quantity)]);
  }
  return [...parts]
    .map(([commodity, list]) => [commodity, decimalSum(list)] as const)
    .filter(([, sum]) => sum !== "0")
    .map(([commodity, sum]) => `${commodity}\0${sum}`)
    .sort();
};

/**
 * The reference rows of several ledgers put together: the rows of one account and commodity that are in more than one ledger are added
 * exactly (units, and cost, value and cost value per commodity), a zero sum is left out of a list, a units sum of zero is `0` and a row
 * with nothing left in it is dropped; a row of one ledger passes unchanged. `summed` are the keys that were added.
 */
export function sumHoldingRows(perLedger: Map<string, HoldingRow>[]): { rows: Map<string, HoldingRow>; summed: Set<string> } {
  const rows = new Map<string, HoldingRow>();
  const summed = new Set<string>();
  for (const key of new Set(perLedger.flatMap((m) => [...m.keys()]))) {
    const found = perLedger.flatMap((m) => m.get(key) ?? []);
    const [only] = found;
    if (found.length === 1 && only) {
      rows.set(key, only);
      continue;
    }
    summed.add(key);
    const row = {
      units: decimalSum(found.map((r) => parseDecimal(r.units))),
      cost: sumLines(found.map((r) => r.cost)),
      value: sumLines(found.map((r) => r.value)),
      costValue: sumLines(found.map((r) => r.costValue)),
    };
    if (!isEmptyRow(row)) rows.set(key, row);
  }
  return { rows, summed };
}

/**
 * How our rows for summed keys must look: no zero sum in a list, a units sum of zero written `0`, and no row with nothing in it
 * (the by-value comparison cannot see these). Null when they do.
 */
export function summedShape(holdings: Holding[], summed: Set<string>): string | null {
  const zero = (text: string): boolean => decimalSum([parseDecimal(text)]) === "0";
  for (const h of holdings) {
    if (!summed.has(rowKey(h.account, h.commodity))) continue;
    const at = `${h.account} [${h.commodity}]`;
    for (const [field, list] of [["cost", h.cost], ["value", h.value], ["cost_value", h.cost_value]] as const) {
      const hit = list.find((q) => zero(q.quantity));
      if (hit) return `${at} ${field}: a sum of zero is listed (${hit.quantity} ${hit.commodity})`;
    }
    if (zero(h.units) && h.units !== "0") return `${at} units: a sum of zero is written ${h.units}, not 0`;
    if (zero(h.units) && !h.cost.length && !h.value.length && !h.cost_value.length) return `${at}: a row with nothing in it is listed`;
  }
  return null;
}

/**
 * Compare our holdings with the summed reference rows. A row compares exactly when it is in `exact` (a row of one Beancount ledger
 * that passed unchanged); every other row by value, places ignored: that is the rest of the single rows (hledger gives values) and
 * the summed ones. Rows with nothing in them count as absent on both sides.
 */
export function diffSetHoldings(theirs: Map<string, HoldingRow>, ours: Holding[], exact: Set<string>): string | null {
  const only = (rows: Map<string, HoldingRow>, keep: (key: string) => boolean, map = (row: HoldingRow) => row) =>
    new Map([...rows].filter(([key]) => keep(key)).map(([key, row]) => [key, map(row)] as const));
  const isExact = (key: string) => exact.has(key);
  const byValue = (row: HoldingRow): HoldingRow => ({ units: decimalSum([parseDecimal(row.units)]), cost: sumLines([row.cost]), value: sumLines([row.value]), costValue: sumLines([row.costValue]) });
  return (
    diffHoldingRows(only(theirs, isExact), only(oursAsExactRows(ours), isExact), "reference") ??
    diffHoldingRows(only(theirs, (k) => !isExact(k), byValue), only(oursAsRows(ours), (k) => !isExact(k)), "reference")
  );
}

/**
 * The files of `hledger prices` rows (one per row, as indexes into `texts`), when it does not say: rows of a date are taken in file
 * order, each file's `P` lines of that date in turn. Null when the files hold fewer `P` lines of a date than there are rows.
 */
export function attributePrices(dates: string[], texts: string[]): number[] | null {
  const left = texts.map((text) => {
    const byDate = new Map<string, number>();
    for (const { date } of priceLines([text])) byDate.set(date, (byDate.get(date) ?? 0) + 1);
    return byDate;
  });
  const out: number[] = [];
  for (const date of dates) {
    const file = left.findIndex((m) => (m.get(date) ?? 0) > 0);
    if (file < 0) return null;
    left[file]?.set(date, (left[file]?.get(date) ?? 0) - 1);
    out.push(file);
  }
  return out;
}

/** The value questions of a set cut down: at most `maxDates` dates (the first, the last, the rest spread evenly) times at most `maxCommodities` (EUR and USD first). */
export function thinQueries(queries: Query[], maxDates = 4, maxCommodities = 4): Query[] {
  const dates = [...new Set(queries.map((q) => q.date))].sort();
  const kept =
    dates.length <= maxDates ? dates : [...new Set(Array.from({ length: maxDates }, (_, i) => dates[Math.floor((i * (dates.length - 1)) / (maxDates - 1))] as string))];
  const found = [...new Set(queries.map((q) => q.commodity))];
  const commodities = [...["EUR", "USD"].filter((c) => found.includes(c)), ...found.filter((c) => c !== "EUR" && c !== "USD")].slice(0, maxCommodities);
  return kept.flatMap((date) => commodities.map((commodity) => ({ date, commodity })));
}

/** The holdings questions of a set: no end and the first, middle and last date of its value questions, in at most three commodities (EUR and USD first). */
export function setHoldingQuestions(values: Query[]): HoldingQuestion[] {
  const dates = [...new Set(values.map((v) => v.date))].sort();
  const ends = [null, ...new Set([dates[0], dates[Math.floor(dates.length / 2)], dates[dates.length - 1]].filter((d): d is string => d !== undefined))];
  const found = [...new Set(values.map((v) => v.commodity))];
  const commodities = [...["EUR", "USD"].filter((c) => found.includes(c)), ...found.filter((c) => c !== "EUR" && c !== "USD")].slice(0, 3);
  return ends.flatMap((end) => (commodities.length ? commodities : ["EUR"]).map((commodity) => ({ end, commodity })));
}

/** One ledger of a set as its reference tool sees it. */
type LedgerReference = {
  ledger: SetLedger;
  texts: string[];
  reject: { message: string; first: Position | null } | null;
  /** The transactions (empty when rejected), and for Beancount the flat postings too. */
  transactions: Transaction[];
  postings: FlatPosting[];
  /** The reference runs of this ledger that are asked again for another question. */
  cache: RunCache;
  runs: BeanRuns;
  /** Beancount: the file the tools read (see `beancountRoot`), and the directory to remove when done. */
  root: string;
  dir: string | null;
};

/** The text of each file of a ledger; of a tree, the texts of all the files read from each start, put together. */
function ledgerTexts({ paths }: SetLedger): string[] {
  const tree = paths.layout;
  if (!tree) return paths.map((p) => readFileSync(p, "utf8"));
  return paths.map((start) =>
    tree.reference
      .filter((f) => tree.position(f.name) === tree.position(start))
      .map((f) => f.text)
      .join("\n"),
  );
}

async function referenceOf(ledger: SetLedger): Promise<LedgerReference> {
  const base = { ledger, texts: ledgerTexts(ledger), cache: new Map(), runs: new Map(), root: ledger.paths[0] as string, dir: null };
  if (ledger.format === "hledger") {
    const ref = await runHledger(ledger.paths);
    return ref.ok
      ? { ...base, reject: null, transactions: ref.transactions, postings: [] }
      : { ...base, reject: { message: ref.message, first: ref.first }, transactions: [], postings: [] };
  }
  const { root, dir } = beancountRoot(ledger.paths);
  const { name, alias } = layoutOf(ledger.paths);
  // The root is a copy of the first file: what the tools say about it is about that file.
  if (dir) for (const path of [root, realpathSync(root)]) alias(path, name(ledger.paths[0] as string));
  const rooted = { ...base, root, dir };
  try {
    const rejection = await runBeanCheck(root, ledger.paths.layout ? name : undefined);
    if (rejection) return { ...rooted, reject: rejection, transactions: [], postings: [] };
    return { ...rooted, reject: null, ...(await queryBeancount(root)) };
  } catch (error) {
    if (dir) rmSync(dir, { recursive: true, force: true });
    throw error;
  }
}

const labelOf = (ledger: SetLedger): string => ledger.paths.map((p) => basename(p)).join("+");

/** `postings()` of the set against each ledger's postings, put in the merged order. */
async function compareSetPostings(paths: CasePaths, refs: LedgerReference[], ours: FlatPosting[]): Promise<Verdict> {
  const { name, position } = layoutOf(paths);
  try {
    const lists: (HledgerRow[] | FlatPosting[])[] = [];
    for (const r of refs) {
      if (r.ledger.format === "beancount") {
        // bean-query orders by file name; the set is ordered by the position of the file.
        lists.push(inSetOrder(r.postings, (row) => ({ date: row.date, file: position(row.file) })));
        continue;
      }
      const csv = await runHledgerText(r.ledger.paths, ["print", "--location", "-O", "csv"]);
      if (csv.exitCode !== 0) return { status: "FAIL", note: `hledger fails (${csv.stderr.split("\n")[0]}) where plain print passes` };
      lists.push(decodeHledgerPostings(csv.stdout, r.ledger.paths, locationNames(r.ledger.paths)));
    }
    const order = mergeOrder(lists.map((rows) => rows.map((row) => ({ date: row.date, file: position(row.file) }))));
    const parts = splitLists(ours, order, refs.length);
    if (!parts) return { status: "FAIL", note: `length reference=${order.length} ours=${ours.length}` };
    for (const [i, r] of refs.entries()) {
      const diff =
        r.ledger.format === "beancount"
          ? firstDiff(postingNames(lists[i] as FlatPosting[], name), postingNames(parts[i] as FlatPosting[], name))
          : diffPostings(lists[i] as HledgerRow[], parts[i] as FlatPosting[]);
      if (diff) return { status: "FAIL", note: `${labelOf(r.ledger)}: ${diff}` };
    }
    return { status: "PASS", note: "" };
  } catch (error) {
    return failed(error);
  }
}

/** `prices()` of the set against each ledger's prices, put in the merged order. */
async function compareSetPrices(paths: CasePaths, refs: LedgerReference[], ours: PriceDirective[]): Promise<Verdict> {
  const { position } = layoutOf(paths);
  try {
    const keys: MergeKey[][] = [];
    const hledgerRows = new Map<number, PriceRow[]>();
    for (const [i, r] of refs.entries()) {
      if (r.ledger.format === "beancount") {
        const lines = await beanRowsCached(r.runs, r.root, PRICE_LINES_QUERY);
        keys.push(lines.map((line) => ({ date: line[0] as string, file: position(line[2] as string) })));
        continue;
      }
      const ref = await runHledgerPrices(r.ledger.paths);
      if (!ref.ok) return { status: "FAIL", note: `hledger fails (${ref.message}) where plain print passes` };
      const files = attributePrices(ref.rows.map((row) => row.date), r.texts);
      if (!files) return { status: "FAIL", note: `cannot tell which file each of hledger's prices is in (${labelOf(r.ledger)})` };
      hledgerRows.set(i, ref.rows);
      keys.push(ref.rows.map((row, k) => ({ date: row.date, file: position(r.ledger.paths[files[k] as number] as string) })));
    }
    const order = mergeOrder(keys);
    const parts = splitLists(ours, order, refs.length);
    if (!parts) return { status: "FAIL", note: `length reference=${order.length} ours=${ours.length}` };
    for (const [i, r] of refs.entries()) {
      const part = parts[i] as PriceDirective[];
      if (r.ledger.format === "beancount") {
        // The table lists by line, ours by file and then line: put ours in the table's order to compare row by row.
        const lines = await beanRowsCached(r.runs, r.root, PRICE_LINES_QUERY);
        const key = (date: string, file: string, line: number | string) => `${date} ${position(file)}:${line}`;
        const aligned = alignTo(part, (p) => key(p.date, p.file, p.line), lines.map((l) => key(l[0] as string, l[2] as string, l[1] as string)));
        if (!aligned) return { status: "FAIL", note: `${labelOf(r.ledger)}: our prices are not the entries bean-query lists` };
        const verdict = await compareBeanPrices(r.root, aligned, r.runs);
        if (verdict.status !== "PASS") return { ...verdict, note: `${labelOf(r.ledger)}: ${verdict.note}` };
      } else {
        const [names, texts] = paths.layout ? priceFiles(paths) : [r.ledger.paths, r.texts];
        const diff = diffPrices(hledgerRows.get(i) as PriceRow[], part, names, texts);
        if (diff) return { status: "FAIL", note: `${labelOf(r.ledger)}: ${diff}` };
      }
    }
    return { status: "PASS", note: "" };
  } catch (error) {
    return failed(error);
  }
}

/**
 * `at_cost()` or `value()` of the set against each ledger's own answer: ours is cut by the order of `transactions()` and each part
 * compared with the reference's for its ledger (hledger's `print` with `extra`, bean-query's `query`). `booked` are ours as booked.
 */
async function compareSetDerived(
  refs: LedgerReference[],
  order: Origin[],
  booked: Transaction[],
  paths: CasePaths,
  extra: string[],
  query: string,
  call: (ledger: ReturnType<typeof wasm.load>) => string,
  ignorePlaces: boolean,
): Promise<Verdict> {
  const ours = runOursQuery(paths, call);
  if (!("answer" in ours)) return refusal(ours, "the reference");
  const [parts, bookedParts] = [splitLists(ours.answer, order, refs.length), splitLists(booked, order, refs.length)];
  if (!parts || !bookedParts) return { status: "FAIL", note: `length reference=${order.length} ours=${ours.answer.length}` };
  for (const [i, r] of refs.entries()) {
    let verdict: Verdict;
    if (r.ledger.format === "beancount") {
      // The rows are in the reference's order of transactions (by line); ours are by file and then line.
      const [ours, booked] = [parts[i] as Transaction[], bookedParts[i] as Transaction[]];
      const key = (t: Transaction) => `${t.date} ${layoutOf(paths).position(t.source.file)}:${t.source.line}`;
      const at = alignTo(Array.from(ours.keys()), (k) => key(booked[k] as Transaction), r.transactions.map(key));
      if (!at) return { status: "FAIL", note: `${labelOf(r.ledger)}: our transactions are not the ones bean-query lists` };
      verdict = await compareBeanAnswer(r.root, query, at.map((k) => booked[k] as Transaction), at.map((k) => ours[k] as Transaction), r.runs);
    } else {
      const ref = await runHledger(r.ledger.paths, extra);
      const diff = ref.ok ? diffTransactions(ref.transactions, parts[i] as Transaction[], ignorePlaces, layoutOf(paths).name) : null;
      verdict = !ref.ok ? { status: "FAIL", note: `hledger fails (${ref.message}) where plain print passes` } : diff ? { status: "FAIL", note: diff } : { status: "PASS", note: "" };
    }
    if (verdict.status !== "PASS") return { ...verdict, note: `${labelOf(r.ledger)}: ${verdict.note}` };
  }
  return { status: "PASS", note: "" };
}

/**
 * `holdings()` of the set against the reference rows of each ledger added up (`sumHoldingRows`). A commodity hledger cannot ask for alone
 * (`cur:` is case-insensitive) is left out of every ledger and of ours, and the verdict is a SKIP if the rest agrees.
 */
async function compareSetHoldings(paths: string[], refs: LedgerReference[], q: HoldingQuestion): Promise<Verdict> {
  const ours = runOursHoldings(paths, { commodity: q.commodity, end: q.end, today: localToday() });
  if (!("holdings" in ours)) return refusal(ours, "the reference");
  const order = holdingsInOrder(ours.holdings);
  if (order) return { status: "FAIL", note: order };
  try {
    const skipped = new Set<string>();
    let perLedger: Map<string, HoldingRow>[] = [];
    for (const r of refs) {
      if (r.ledger.format === "hledger") {
        const found = await hledgerHoldingRows(r.ledger.paths, q, r.cache, ours.holdings.map((h) => h.commodity), true);
        for (const c of found.skipped) skipped.add(c);
        perLedger.push(found.rows);
      } else {
        const through = q.end ? previousDay(q.end) : null;
        perLedger.push(await beanHoldingRows(r.root, { through, commodity: q.commodity }, r.runs));
      }
    }
    const left = (key: string) => !skipped.has(key.split("\0")[1] as string);
    perLedger = perLedger.map((rows) => new Map([...rows].filter(([key]) => left(key))));
    const { rows, summed } = sumHoldingRows(perLedger);
    // A Beancount row that passed unchanged compares exactly, unless another ledger mentions its account: that ledger may hold a zero
    // row of it (hledger gives none), and adding that changes the places.
    const exact = new Set<string>();
    for (const [i, r] of refs.entries())
      if (r.ledger.format === "beancount")
        for (const key of perLedger[i]?.keys() ?? []) {
          const account = key.split("\0")[0] as string;
          if (!summed.has(key) && refs.every((o, j) => j === i || !o.texts.some((t) => t.includes(account)))) exact.add(key);
        }
    const mine = ours.holdings.filter((h) => !skipped.has(h.commodity));
    const diff = diffSetHoldings(rows, mine, exact) ?? summedShape(mine, summed);
    if (diff) return { status: "FAIL", note: diff };
    return skipped.size ? { status: "SKIP", note: `cur: cannot tell ${[...skipped].join(", ")} from another commodity` } : { status: "PASS", note: "" };
  } catch (error) {
    return failed(error);
  }
}

/** The value questions of a set: those of each ledger (hledger's from its `P` lines, Beancount's from its price table), cut down by `thinQueries`. */
async function setValueQueries(refs: LedgerReference[]): Promise<Query[]> {
  const all: Query[] = [];
  const hledgerTexts = refs.filter((r) => r.ledger.format === "hledger").flatMap((r) => r.texts);
  all.push(...valueQueries(hledgerTexts));
  for (const r of refs) {
    if (r.ledger.format !== "beancount") continue;
    const rows = await beanRowsCached(r.runs, r.root, PRICE_QUERY).catch(() => [] as string[][]);
    const [first] = rows;
    all.push(...beanValueQueries(rows.map((row) => row[0] as string), first ? { from: first[1] as string, to: first[3] as string } : null, r.transactions));
  }
  return thinQueries(all);
}

/**
 * Compare a set of several ledgers (see "Several ledgers" in the README): the reference per ledger, merged, against the wasm loaded with
 * the whole set. The first error when some ledger is rejected; else the transactions, `postings()`, `prices()`, `atCost()`, `value()` and
 * `holdings()`. A set with an `unsupported-syntax` finding is a SKIP.
 */
async function compareMulti(
  paths: string[],
  ignorePlaces: boolean,
  queries: Query[] | undefined,
  holdings: boolean | HoldingQuestion[],
): Promise<Comparison> {
  const ledgers = ledgersOf(paths);
  // Not Promise.all: when one ledger's setup throws, the others' temporary directories still have to be removed.
  const settled = await Promise.allSettled(ledgers.map(referenceOf));
  const refs = settled.flatMap((s) => (s.status === "fulfilled" ? [s.value] : []));
  try {
    const failure = settled.find((s): s is PromiseRejectedResult => s.status === "rejected");
    if (failure) throw failure.reason;
    return await compareMultiWith(paths, ignorePlaces, queries, holdings, ledgers, refs);
  } finally {
    for (const r of refs) if (r.dir) rmSync(r.dir, { recursive: true, force: true });
  }
}

async function compareMultiWith(
  paths: string[],
  ignorePlaces: boolean,
  queries: Query[] | undefined,
  holdings: boolean | HoldingQuestion[],
  ledgers: SetLedger[],
  refs: LedgerReference[],
): Promise<Comparison> {
  const ours = runOurs(paths);
  const stop = (raw: Verdict): Comparison => ({ raw, cost: null, values: [], postings: null, prices: null, holdings: [], plainledger: null, multi: true });
  if ("thrown" in ours) return stop({ status: "FAIL", note: `wasm threw: ${ours.thrown}` });
  const errors = ours.findings.filter((f) => f.severity === "error");
  const unsupported = ours.findings.find((f) => f.code === "unsupported-syntax");
  if (unsupported) return stop({ status: "SKIP", note: `unsupported: ${unsupported.details.construct ?? "?"}` });
  // The reference's names are the root file's, read through the root that includes the others.
  const beancountRef = refs.find((r) => r.ledger.format === "beancount");
  const rootsDiff = beancountRef ? await rootsDifference(beancountRef.root, ours.roots) : null;
  if (rootsDiff) return stop({ status: "FAIL", note: rootsDiff });
  const rejections = refs.flatMap((r, ledger): SetRejection[] => (r.reject ? [{ ledger, format: r.ledger.format, ...r.reject }] : []));
  const expected = expectedFirstError(rejections, paths, ledgers);
  const { name, position } = layoutOf(paths);
  if (expected)
    return stop(expected.format === "hledger" ? compareRejection(expected, errors, name) : compareFirstError(expected, errors, ours.findings, name));
  if (errors[0]) return stop({ status: "FAIL", note: `ours reports ${errors[0].code} at line ${errors[0].line}, the reference accepts` });

  const order = mergeOrder(refs.map((r) => r.transactions.map((t) => ({ date: t.date, file: position(t.source.file) }))));
  const diff = diffTransactions(mergeLists(refs.map((r) => r.transactions), order), normalizeOurs(ours.transactions), ignorePlaces, name);
  if (diff) return stop({ status: "FAIL", note: diff });
  const raw: Verdict = { status: "PASS", note: ignorePlaces ? "same values (places may differ)" : "" };

  const postings = await compareSetPostings(paths, refs, ours.postings);
  const prices = await compareSetPrices(paths, refs, ours.prices);
  const derived = (extra: string[], query: string, call: (ledger: ReturnType<typeof wasm.load>) => string) =>
    compareSetDerived(refs, order, ours.transactions, paths, extra, query, call, ignorePlaces);
  const cost = await derived(["--cost"], COST_QUERY, (ledger) => ledger.atCost());
  const questions = queries ?? (await setValueQueries(refs));
  const values: Comparison["values"] = [];
  for (const query of questions)
    values.push({ query, verdict: await derived([`--value=${query.date},${query.commodity}`], convertedQuery(query.date, query.commodity), (ledger) => ledger.value(query.date, query.commodity)) });
  const held: Comparison["holdings"] = [];
  if (holdings)
    for (const question of holdings === true ? setHoldingQuestions(questions) : holdings) held.push({ question, verdict: await compareSetHoldings(paths, refs, question) });
  return { raw, cost, values, postings, prices, holdings: held, plainledger: null, multi: true };
}

const JOBS = 8;

/** Verdicts by status, and the SKIPs by why (`skipReason`). */
export type Counts = { PASS: number; FAIL: number; SKIP: number; why: Record<string, number> };
export const counts = (): Counts => ({ PASS: 0, FAIL: 0, SKIP: 0, why: {} });

/**
 * What a SKIP's note says was refused: the construct of an `unsupported-syntax` refusal, `document`, or `cur`. The note
 * may carry `summarize`'s prefix (`value=DATE,COMM: `).
 */
export function skipReason(note: string): string {
  const m = /(?:^|: )(?:unsupported: |unsupported-syntax )(\S+)/.exec(note);
  if (m) return m[1] as string;
  if (/(?:^|: )ignored: document/.test(note)) return "document";
  if (/(?:^|: )cur: /.test(note)) return "cur";
  return note === "" ? "?" : note;
}

/**
 * The refusals the corpus and the fuzzers are known to meet (spec/README.md lists what ledgermill refuses). A SKIP for
 * anything else is printed as `UNEXPECTED SKIP` and makes the exit code 1: a new refusal must not hide in a count.
 */
export const EXPECTED_SKIPS: ReadonlySet<string> = new Set([
  // Beancount value()/holdings() with a zero price in a pair priced both ways (spec/beancount/convert-rates.md).
  "price-both-ways",
  // hledger --cost with conversion pairs next to several priced postings or an assignment (Ledger::at_cost).
  "cost-conversion-postings",
  // hledger: a priced posting on a conversion account, or several after an odd run (spec/hledger/conversion.md).
  "conversion-postings",
  // The harness, not ledgermill: hledger's `cur:` query cannot tell this commodity from another (compareHoldings).
  "cur",
  // Beancount `document`: an ignored-syntax warning, bean-check looks at the file (spec/README.md).
  "document",
  // The set of spec/beancount/probes/several-files/ with the refused file in it: a refused file refuses its set.
  "plugin",
]);

export function count(t: Counts, v: Verdict): void {
  t[v.status]++;
  if (v.status !== "SKIP") return;
  const why = skipReason(v.note);
  t.why[why] = (t.why[why] ?? 0) + 1;
}

/** `N pass, N fail, N skip`, then the SKIPs by why: `(price-both-ways 38)`. */
export const countsLine = (t: Counts) => {
  const why = Object.entries(t.why).sort(([a], [b]) => a.localeCompare(b));
  return `${t.PASS} pass, ${t.FAIL} fail, ${t.SKIP} skip${why.length ? ` (${why.map(([k, n]) => `${k} ${n}`).join(", ")})` : ""}`;
};

/** The SKIP reasons of `ts` not in `EXPECTED_SKIPS`, with their counts. */
export function unexpectedSkips(...ts: Counts[]): Record<string, number> {
  const out: Record<string, number> = {};
  for (const t of ts) for (const [k, n] of Object.entries(t.why)) if (!EXPECTED_SKIPS.has(k)) out[k] = (out[k] ?? 0) + n;
  return out;
}

const total = (...ts: Counts[]): Counts => {
  const all = counts();
  for (const t of ts) {
    all.PASS += t.PASS;
    all.FAIL += t.FAIL;
    all.SKIP += t.SKIP;
    for (const [k, n] of Object.entries(t.why)) all.why[k] = (all.why[k] ?? 0) + n;
  }
  return all;
};

/** `N pass, N fail (N changed, N returned unchanged)`: unchanged files include the ones the formatter's safety check gave back. */
export const formatLine = (t: Tallies): string =>
  `${t.format.PASS} pass, ${t.format.FAIL} fail (${t.formatted.changed} changed, ${t.formatted.unchanged} returned unchanged)`;

/** The same for Beancount files, with how our text compares with `bean-format`'s. */
export const beanFormatLine = (t: Tallies): string => {
  const { format, formatted, reference: r } = t.beanFormat;
  return `${format.PASS} pass, ${format.FAIL} fail (${formatted.changed} changed, ${formatted.unchanged} returned unchanged; bean-format: ${r.equal} equal, ${r.design} differ by design, ${r.none} no reference)`;
};

/** The tallies of what a hledger case compared besides the raw comparison. */
export type Tallies = {
  cost: Counts;
  value: Counts;
  postings: Counts;
  prices: Counts;
  holdings: Counts;
  plainledger: Counts;
  /** `format()` on hledger files: the verdicts, and how many cases it changed or returned as they were. */
  format: Counts;
  formatted: { changed: number; unchanged: number };
  /** `format()` on Beancount files: the same, and the files by how they compare with `bean-format` (`BeanFormatReference`). */
  beanFormat: { format: Counts; formatted: { changed: number; unchanged: number }; reference: Record<BeanFormatReference, number> };
  /** What a Beancount case compared: `Ledger::at_cost()`, `value()`, `prices()` and `holdings()` against bean-query. */
  beancount: { cost: Counts; value: Counts; prices: Counts; holdings: Counts };
  /** What a set of several ledgers compared besides the transactions and the first error. */
  multi: { postings: Counts; prices: Counts; cost: Counts; value: Counts; holdings: Counts };
};
export const tallies = (): Tallies => ({
  cost: counts(),
  value: counts(),
  postings: counts(),
  prices: counts(),
  holdings: counts(),
  plainledger: counts(),
  format: counts(),
  formatted: { changed: 0, unchanged: 0 },
  beanFormat: { format: counts(), formatted: { changed: 0, unchanged: 0 }, reference: { equal: 0, design: 0, none: 0 } },
  beancount: { cost: counts(), value: counts(), prices: counts(), holdings: counts() },
  multi: { postings: counts(), prices: counts(), cost: counts(), value: counts(), holdings: counts() },
});

function tallyFormat({ verdict, changed, reference }: FormatCheck, t: Tallies): void {
  const own = reference === undefined ? t : t.beanFormat;
  count(own.format, verdict);
  own.formatted[changed ? "changed" : "unchanged"]++;
  if (reference !== undefined) t.beanFormat.reference[reference]++;
}

/** Add what a hledger case compared under `--cost`, `--value`, `postings()`, `prices()` and `holdings()` to the tallies. */
export function tally(c: Comparison, t: Tallies): void {
  if (c.formatCheck) tallyFormat(c.formatCheck, t);
  if (c.multi) {
    const m = t.multi;
    if (c.postings) count(m.postings, c.postings);
    if (c.prices) count(m.prices, c.prices);
    if (c.cost) count(m.cost, c.cost);
    for (const { verdict } of c.values) count(m.value, verdict);
    for (const { verdict } of c.holdings) count(m.holdings, verdict);
    return;
  }
  if (c.format === "beancount") {
    const b = t.beancount;
    if (c.cost) count(b.cost, c.cost);
    for (const { verdict } of c.values) count(b.value, verdict);
    if (c.prices) count(b.prices, c.prices);
    for (const { verdict } of c.beanHoldings ?? []) count(b.holdings, verdict);
    return;
  }
  if (c.cost) count(t.cost, c.cost);
  for (const { verdict } of c.values) count(t.value, verdict);
  if (c.postings) count(t.postings, c.postings);
  if (c.prices) count(t.prices, c.prices);
  for (const { verdict } of c.holdings) count(t.holdings, verdict);
  if (c.plainledger) count(t.plainledger, c.plainledger.verdict);
}

/**
 * Run `cases` (hledger in parallel) and print one line each in order (only non-PASS with `quiet`), then the totals;
 * exit code 1 on any FAIL. A hledger case is compared raw, under `--cost`, and under `--value` at several
 * dates and commodities when it has `P` lines (see `compareAll`); its line shows the worst of them.
 */
export async function runCases(
  cases: { name: string; paths: string[]; ignorePlaces?: boolean; plainledger?: boolean; formatOnly?: boolean }[],
  quiet: boolean,
): Promise<void> {
  const comparisons: Comparison[] = [];
  const formatOnly: (FormatCheck | undefined)[] = [];
  let next = 0;
  const worker = async () => {
    while (next < cases.length) {
      const i = next++;
      const c = cases[i] as { paths: string[]; ignorePlaces?: boolean; plainledger?: boolean; formatOnly?: boolean };
      if (c.formatOnly) formatOnly[i] = await compareFormat(c.paths);
      else comparisons[i] = await compareAll(c.paths, c.ignorePlaces, undefined, { plainledger: c.plainledger, holdings: true });
    }
  };
  await Promise.all(Array.from({ length: JOBS }, worker));

  const totals = { hledger: counts(), beancount: counts(), multi: counts() };
  const t = tallies();
  const changes: string[] = [];
  for (const [i, c] of cases.entries()) {
    const only = formatOnly[i];
    if (only) {
      // Not counted in the raw totals: the file is only asked to format (the files ledgermill refuses).
      tallyFormat(only, t);
      if (!quiet || only.verdict.status !== "PASS") console.log(`${only.verdict.status} ${c.name}  format${only.verdict.note ? `: ${only.verdict.note}` : ""}`);
      continue;
    }
    const comparison = comparisons[i] as Comparison;
    count(totals[comparison.multi ? "multi" : isBeancountPath(c.paths[0] ?? "") ? "beancount" : "hledger"], comparison.raw);
    tally(comparison, t);
    if (comparison.plainledger?.changes) changes.push(`${c.name}: ${comparison.plainledger.changes}`);
    const v = summarize(comparison);
    if (!quiet || v.status !== "PASS") console.log(`${v.status} ${c.name}${v.note ? `  ${v.note}` : ""}`);
  }
  const { hledger: h, beancount: b } = totals;
  if (h.PASS + h.FAIL + h.SKIP > 0 && b.PASS + b.FAIL + b.SKIP > 0) console.log(`\nhledger:   ${countsLine(h)}\nbeancount: ${countsLine(b)}`);
  console.log(`\nhledger postings: ${countsLine(t.postings)}\nhledger prices:   ${countsLine(t.prices)}`);
  console.log(`hledger format:   ${formatLine(t)}`);
  if (t.beanFormat.format.PASS + t.beanFormat.format.FAIL > 0) console.log(`beancount format: ${beanFormatLine(t)}`);
  console.log(`hledger --cost:  ${countsLine(t.cost)}\nhledger --value: ${countsLine(t.value)} (one per date and commodity asked)`);
  console.log(`hledger holdings: ${countsLine(t.holdings)} (one per end date and commodity asked)`);
  console.log(`Plainledger's reads: ${countsLine(t.plainledger)} (journals of the app corpus)`);
  const b2 = t.beancount;
  if (total(b2.cost, b2.value, b2.prices, b2.holdings).PASS > 0 || total(b2.cost, b2.value, b2.prices, b2.holdings).FAIL > 0) {
    console.log(`\nbeancount prices:   ${countsLine(b2.prices)}\nbeancount cost:     ${countsLine(b2.cost)}`);
    console.log(`beancount value:    ${countsLine(b2.value)} (one per date and commodity asked)`);
    console.log(`beancount holdings: ${countsLine(b2.holdings)} (units and holdings queries, one per date and commodity asked)`);
  }
  if (totals.multi.PASS + totals.multi.FAIL + totals.multi.SKIP > 0) {
    const m = t.multi;
    console.log(`\nmulti-ledger: ${countsLine(totals.multi)} (transactions and first errors of sets of several ledgers)`);
    console.log(`multi-ledger postings: ${countsLine(m.postings)}\nmulti-ledger prices:   ${countsLine(m.prices)}\nmulti-ledger --cost:   ${countsLine(m.cost)}`);
    console.log(`multi-ledger --value:  ${countsLine(m.value)} (one per date and commodity asked)\nmulti-ledger holdings: ${countsLine(m.holdings)} (one per end date and commodity asked)`);
  }
  if (changes.length > 0)
    console.log(`\nPlainledger's figures that change with real postings only (expected; a virtual posting on a tracked account):\n${changes.map((c) => `  ${c}`).join("\n")}`);
  const all = total(h, b, totals.multi, t.cost, t.value, t.postings, t.prices, t.holdings, t.plainledger, t.format, t.beanFormat.format, b2.cost, b2.value, b2.prices, b2.holdings, ...Object.values(t.multi));
  console.log(`\n${countsLine(all)}`);
  const unexpected = unexpectedSkips(all);
  for (const [k, n] of Object.entries(unexpected)) console.log(`UNEXPECTED SKIP ${k} (${n}): a refusal not in EXPECTED_SKIPS (lib.ts)`);
  if (all.FAIL > 0 || Object.keys(unexpected).length > 0) process.exitCode = 1;
}
