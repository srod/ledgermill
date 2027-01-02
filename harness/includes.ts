// The hledger include trees of compare.ts (spec/includes.md): the probe trees of spec/hledger/probes/includes/, compared like
// any case, and the trees whose result differs from hledger's by an approved rule, asserted on both sides.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { blankLines, type TreeCase, type TreeFile, treeCase } from "./include-tree.ts";
import { compareAll, layoutOf, ourAnswers, runHledger, runOurs, summarize, type Transaction } from "./lib.ts";

const PROBES = join(import.meta.dir, "..", "spec/hledger/probes/includes");

/** The probe files `names` of `dir`, in the order given. */
const probe = (dir: string, names: string[]): TreeFile[] => names.map((name) => ({ name, text: readFileSync(join(PROBES, dir, name), "utf8") }));

export type IncludeTree = {
  name: string;
  files: TreeFile[];
  /** The files hledger is run on, and Beancount files, in manifest order. */
  starts: string[];
  startOf?: Record<string, string>;
  /** The result depends on which file is listed first (a cycle without a start). */
  ordered?: true;
};

/** One probe tree: `names` are its `.journal` files, the start first. */
const tree = (dir: string, names: string[], more: Partial<Pick<IncludeTree, "starts" | "ordered">> = {}): IncludeTree => {
  const files = names.map((n) => (n.includes(".") ? n : `${n}.journal`));
  return { name: `${dir}/${names[0]}`, files: probe(dir, files), starts: [files[0] as string], ...more };
};

const txn = (date: string, description: string, account = "assets:cash"): string => `${date} ${description}\n    ${account}  1 EUR\n    equity:float\n`;
const bean = (date: string, description: string, opens = true): string =>
  `${opens ? "2000-01-01 open Assets:Cash\n2000-01-01 open Equity:Float\n" : ""}${date} * "${description}"\n  Assets:Cash  1 EUR\n  Equity:Float\n`;

/** Two probe trees in directories of their own, both with a `main.journal`, and Beancount files between their files. */
function mixedTrees(): IncludeTree[] {
  const under = (dir: string, files: TreeFile[]) => files.map((f) => ({ name: `${dir}/${f.name}`, text: f.text }));
  const [main, entry, part] = under("a", probe("order", ["main.journal", "branch/entry.journal", "branch/deep/part.journal"])) as [TreeFile, TreeFile, TreeFile];
  const [scope, child] = under("b", probe("scope", ["main.journal", "child.journal"])) as [TreeFile, TreeFile];
  const before = { name: "a/before.beancount", text: bean("2026-04-08", "Beancount listed before") };
  const after = { name: "b/after.beancount", text: bean("2026-04-08", "Beancount listed after", false) };
  const startOf = { [entry.name]: main.name, [part.name]: main.name, [child.name]: scope.name };
  return [
    // The deepest child is listed before the Beancount file and its start after it: a shared date goes by the start.
    { name: "mixed: order tree around a Beancount file", files: [part, before, main, entry], starts: [before.name, main.name], startOf },
    { name: "mixed: order tree before a Beancount file", files: [main, entry, part, before], starts: [main.name, before.name], startOf },
    { name: "several starts: two trees with a main.journal each", files: [main, entry, part, scope, child], starts: [main.name, scope.name], startOf },
    {
      name: "mixed: two trees interleaved with two Beancount files",
      files: [child, part, before, scope, entry, after, main],
      starts: [before.name, scope.name, after.name, main.name],
      startOf,
    },
  ];
}

const flatTrees: IncludeTree[] = [
  {
    name: "flat: two files of one basename",
    files: [
      { name: "left/part.journal", text: txn("2026-04-08", "Left part") },
      { name: "right/part.journal", text: txn("2026-04-08", "Right part") },
    ],
    starts: ["left/part.journal", "right/part.journal"],
  },
  {
    name: "flat: hledger and Beancount without include",
    files: [
      { name: "a.journal", text: txn("2026-04-08", "Hledger row") },
      { name: "b.beancount", text: bean("2026-04-08", "Beancount row") },
    ],
    starts: ["a.journal", "b.beancount"],
  },
];

/** The probe trees the engine and hledger must answer alike, accepted and rejected. */
export function parityTrees(): IncludeTree[] {
  const rootless = probe("rootless-cycle", ["main.journal", "peer.journal"]);
  const [rootMain, peer] = rootless as [TreeFile, TreeFile];
  const other = { name: "other.journal", text: txn("2026-04-08", "Unrelated start") };
  return [
    tree("order", ["main", "branch/entry.journal", "branch/deep/part.journal"]),
    tree("scope", ["main", "child"]),
    tree("wildcard", ["main", "parts/z.journal", "parts/a.journal"]),
    tree("balances", ["ties", "ties-child"]),
    tree("balances", ["ties-wrong", "ties-child"]),
    tree("balances", ["assign", "set"]),
    tree("balances", ["posting-date", "moved"]),
    ...["parse-parent-early", "parse-parent-late"].map((n) => tree("errors", [n, "parse"])),
    tree("errors", ["parse-then-missing"]),
    tree("errors", ["missing-then-parse"]),
    tree("errors", ["parse-then-cycle", "parse-back"], { ordered: true }),
    tree("errors", ["cycle-then-parse", "back"], { ordered: true }),
    ...["unbalanced-then-missing", "unbalanced-then-parse", "unbalanced-parent-first"].map((n) => tree("errors", [n, "unbalanced"])),
    tree("errors", ["unbalanced-child-first", "unbalanced-late"]),
    tree("errors", ["assertion-then-unbalanced", "unbalanced"]),
    ...["assertion-dates", "assertion-tie-parent", "assertion-tie-child"].map((n) => tree("errors", [n, "assertion"])),
    tree("findings/parse", ["main", "child"]),
    tree("findings/assertion", ["main", "child"]),
    tree("account-types", ["later-line"]),
    tree("account-types", ["from-child", "declare"]),
    tree("account-types", ["to-child", "swap"]),
    tree("account-types", ["siblings", "swap", "declare"]),
    tree("account-types", ["default-names"]),
    tree("account-types", ["default-replaced", "declare"]),
    tree("account-types", ["none"]),
    tree("account-types", ["declare", "swap"], { starts: ["declare.journal", "swap.journal"] }),
    tree("marks", ["main", "declares", "grandchild", "sibling"]),
    tree("marks", ["control", "sibling"]),
    tree("marks", ["up", "only-mark"]),
    tree("marks", ["up-format", "format-mark"]),
    tree("marks", ["restored", "own-default", "own-mark"]),
    tree("marks", ["cleared", "clears", "only-mark"]),
    tree("marks", ["sample", "bare-sample"]),
    tree("marks", ["sample-control", "bare-sample"]),
    ...["inline", "format", "cleared"].map((n) => tree("marks", [`twice-${n}`, `resample-${n}`])),
    ...["default", "decimal-mark"].map((n) => tree("marks", [`twice-${n}`, "resample-default"])),
    tree("marks", ["twice-own", "resample-two"]),
    ...["bare", "bare-format"].map((n) => tree("marks", [`twice-${n}`, `resample-${n}`])),
    tree("marks", ["twice-nested", "resample-middle", "resample-inline"]),
    tree("marks", ["twice-sibling", "resample-middle", "resample-other", "resample-inline"]),
    { ...tree("marks", ["up", "plain", "only-mark"], { starts: ["up.journal", "plain.journal"] }), name: "marks/up then a plain start" },
    tree("prices", ["order", "second"]),
    tree("prices", ["order-back", "second"]),
    tree("prices", ["scope", "own-scope"]),
    tree("prices", ["inherit", "inherited"]),
    tree("prices", ["mark", "only-mark"]),
    tree("declarations", ["main", "names"]),
    tree("lines", ["indented-comment", "child"]),
    tree("lines", ["indented-blank", "child"]),
    tree("lines", ["in-comment"]),
    tree("lines", ["open-comment", "open-comment-child"]),
    tree("lines", ["open-apply", "open-apply-child"]),
    tree("lines", ["child-ends-apply", "end-apply-child"]),
    tree("lines", ["child-ends-alias", "end-alias-child"]),
    // The open alias swallows the include line, so the child is a start of its own.
    tree("lines", ["alias-runs-over-include", "child"], { starts: ["alias-runs-over-include.journal", "child.journal"] }),
    tree("lines", ["alias-inside-child", "alias-child"]),
    tree("lines", ["open-alias", "open-alias-child"]),
    tree("lines", ["indented-after-missing"]),
    tree("lines", ["indented-after-bad-child", "bad-child"]),
    tree("lines", ["indented-text", "child"]),
    tree("lines", ["indented-posting", "child"]),
    tree("lines", ["splits-transaction", "child"]),
    tree("lines", ["ends-transaction", "child"]),
    ...["plain", "bang", "tab", "comment", "prefix"].map((n) => tree("spellings", [`${n}-main`, "room receipt.journal"])),
    ...["quoted", "single-quoted", "bang-missing", "no-path", "uppercase"].map((n) => tree("spellings", [`${n}-main`])),
    tree("missing", ["main"]),
    tree("empty-glob", ["main"]),
    tree("rooted-cycle", ["main", "first", "second"]),
    // A cycle without a start begins at its first manifest file: hledger is given that file.
    { name: "rootless-cycle/main first", files: [rootMain, peer], starts: [rootMain.name], ordered: true },
    { name: "rootless-cycle/peer first", files: [peer, rootMain], starts: [peer.name], ordered: true },
    { name: "rootless-cycle/behind a valid start", files: [other, rootMain, peer], starts: [other.name, rootMain.name], ordered: true },
    ...mixedTrees(),
    ...flatTrees,
  ];
}

/** The same trees with every child listed before the starts, where that must change nothing. */
export function childrenFirst(trees: IncludeTree[]): IncludeTree[] {
  return trees.flatMap((t) => {
    const children = t.files.filter((f) => !t.starts.includes(f.name));
    if (t.ordered || children.length === 0) return [];
    const files = [...children.reverse(), ...t.files.filter((f) => t.starts.includes(f.name))];
    return files.every((f, i) => f === t.files[i]) ? [] : [{ ...t, name: `${t.name} (children first)`, files }];
  });
}

/** Write one tree to disk, ready for `compareAll`. */
export const writeCase = (t: IncludeTree): TreeCase => treeCase({ manifest: t.files, starts: t.starts, startOf: t.startOf });

// ───────────── the approved differences ─────────────
export type Difference = IncludeTree & {
  /** Files on disk that the set does not hold. */
  outside?: TreeFile[];
  /** What hledger gives on the starts: `FILE:LINE DESCRIPTION | COMMODITY QUANTITY` per transaction, or `error FILE:LINE`. */
  hledger: string[];
  /** What the engine gives for the set: its transactions the same way, then each error as `error FILE:LINE CODE`. */
  ours: string[];
  /**
   * The control tree: the same files with only the later repeated directives blanked, or replaced by an include of the
   * declarations they would repeat. hledger on it and the engine on the set must agree, and the engine must answer the set
   * and the control tree alike.
   */
  control?: TreeFile[];
};

export const rows = (transactions: Transaction[], name: (path: string) => string): string[] =>
  transactions.map((t) => {
    const a = t.postings[0]?.amounts[0];
    return `${name(t.source.file)}:${t.source.line} ${t.description} | ${a?.commodity} ${a?.quantity}`;
  });

/** `files` with the lines of `name` edited. */
const edited = (files: TreeFile[], name: string, edit: (text: string) => string): TreeFile[] =>
  files.map((f) => (f.name === name ? { name, text: edit(f.text) } : f));
const blanked = (files: TreeFile[], name: string, lines: number[]) => edited(files, name, (text) => blankLines(text, lines));

export function differences(): Difference[] {
  const repeats = probe("repeats", ["main.journal", "receipt.journal"]);
  const shared = probe("shared", ["main.journal", "left.journal", "right.journal", "receipt.journal"]);
  const noMain = probe("shared", ["receipt.journal", "right.journal", "left.journal"]);
  const receipt = (file: string, line: number, description: string) => `${file}:${line} ${description} | EUR 1`;
  const [shr, left, right] = [receipt("receipt.journal", 1, "Shared receipt"), receipt("left.journal", 1, "Left branch"), receipt("right.journal", 1, "Right branch")];
  const again = receipt("receipt.journal", 1, "Repeated receipt");
  const between = receipt("main.journal", 3, "Between repeats");

  // A repeated file whose declarations still apply at the second visit: its include is replaced by one of those alone.
  const box = (date: string, description: string) => `${date} ${description}\n    assets:box  1,000 EUR\n    income:gift\n`;
  const marked: TreeFile[] = [
    { name: "main.journal", text: `include shared.journal\ncommodity 1.000,00 EUR\n${box("2026-05-02", "between")}include shared.journal\n${box("2026-05-04", "after")}` },
    { name: "shared.journal", text: `commodity 1,000.00 EUR\n${box("2026-05-01", "shared")}` },
  ];
  const markControl = [
    ...edited(marked, "main.journal", (t) => t.replace(/\ninclude shared\.journal\n/, "\ninclude .marks.journal\n")),
    { name: ".marks.journal", text: "commodity 1,000.00 EUR\n" },
  ];
  const swap = "2026-05-02 swap\n    equity:x  -11 USD\n    equity:x  10 EUR\n    assets:dollars  11 USD @@ 10 EUR\n    assets:euros  -10 EUR\n";
  const declared: TreeFile[] = [
    { name: "a.journal", text: "include types/shared.journal\n" },
    { name: "b.journal", text: `include ./types/shared.journal\n${swap}` },
    { name: "types/shared.journal", text: `account equity:x  ; type: V\n${txn("2026-05-01", "shared")}` },
  ];
  const declaredControl = [
    ...edited(declared, "b.journal", (t) => t.replace("include ./types/shared.journal", "include .types.journal")),
    { name: ".types.journal", text: "account equity:x  ; type: V\n" },
  ];

  const self = probe("self", ["main.journal"]);
  const dot = probe("self", ["dot.journal"]);
  const through = probe("self", ["through.journal", "child.journal"]);
  const supplied = probe("out-of-set/supplied", ["main.journal"]);
  const outside = probe("out-of-set", ["outside/receipt.journal"]).map((f) => ({ name: `../${f.name}`, text: f.text }));

  return [
    {
      name: "repeats",
      files: repeats,
      starts: ["main.journal"],
      hledger: [again, between, again, again],
      ours: [again, between],
      control: blanked(repeats, "main.journal", [7, 8]),
    },
    {
      name: "shared",
      files: shared,
      starts: ["main.journal"],
      hledger: [left, shr, right, shr],
      ours: [left, shr, right],
      control: blanked(shared, "right.journal", [5]),
    },
    {
      name: "shared without main",
      files: noMain,
      starts: ["right.journal", "left.journal"],
      startOf: { "receipt.journal": "right.journal" },
      hledger: [right, shr, left, shr],
      ours: [right, shr, left],
      control: blanked(noMain, "left.journal", [5]),
    },
    {
      name: "repeated commodity mark",
      files: marked,
      starts: ["main.journal"],
      hledger: [
        "shared.journal:2 shared | EUR 1000",
        "shared.journal:2 shared | EUR 1000",
        "main.journal:3 between | EUR 1.000",
        "main.journal:7 after | EUR 1000",
      ],
      ours: ["shared.journal:2 shared | EUR 1000", "main.journal:3 between | EUR 1.000", "main.journal:7 after | EUR 1000"],
      control: markControl,
    },
    {
      name: "repeated conversion account across starts",
      files: declared,
      starts: ["a.journal", "b.journal"],
      startOf: { "types/shared.journal": "a.journal" },
      hledger: ["types/shared.journal:2 shared | EUR 1", "types/shared.journal:2 shared | EUR 1", "b.journal:2 swap | USD -11"],
      ours: ["types/shared.journal:2 shared | EUR 1", "b.journal:2 swap | USD -11"],
      control: declaredControl,
    },
    {
      name: "self include",
      files: self,
      starts: ["main.journal"],
      hledger: ["main.journal:1 before | EUR 1", "main.journal:5 after | EUR 1"],
      ours: ["error main.journal:4 include-cycle"],
    },
    {
      name: "self include, ./ spelling",
      files: dot,
      starts: ["dot.journal"],
      hledger: ["dot.journal:2 after dot spelling | EUR 1"],
      ours: ["error dot.journal:1 include-cycle"],
    },
    {
      name: "self include in a child",
      files: through,
      starts: ["through.journal"],
      hledger: ["child.journal:1 child before | EUR 1", "child.journal:5 child after | EUR 1"],
      ours: ["error child.journal:4 include-cycle"],
    },
    {
      name: "outside the set",
      files: supplied,
      outside,
      starts: ["main.journal"],
      hledger: [receipt("main.journal", 1, "Supplied receipt"), receipt("../outside/receipt.journal", 1, "Outside receipt")],
      ours: ["error main.journal:5 include-outside-set"],
    },
  ];
}

/** Null when one difference holds, else what does not. */
export async function checkDifference(d: Difference): Promise<string | null> {
  const written = treeCase({ manifest: d.files, reference: [...d.files, ...(d.outside ?? [])], starts: d.starts, startOf: d.startOf });
  const others: TreeCase[] = [];
  try {
    const { name } = layoutOf(written.paths);
    const ref = await runHledger(written.paths);
    const theirs = ref.ok ? rows(ref.transactions, name) : [`error ${ref.first?.file}:${ref.first?.line}`];
    const want = (side: string, got: string[], expected: string[]) =>
      JSON.stringify(got) === JSON.stringify(expected) ? null : `${side}: expected ${JSON.stringify(expected)}, got ${JSON.stringify(got)}`;
    const ours = runOurs(written.paths);
    if ("thrown" in ours) return `wasm threw: ${ours.thrown}`;
    const errors = ours.findings.filter((f) => f.severity === "error").map((f) => `error ${f.file}:${f.line} ${f.code}`);
    // A set with a cycle or an escape is invalid: its rows are not a ledger.
    const got = errors.length > 0 ? errors : rows(ours.transactions, name);
    const wrong = want("hledger", theirs, d.hledger) ?? want("ours", got, d.ours);
    if (wrong || !d.control) return wrong;

    const control = treeCase({ manifest: d.files, reference: d.control, starts: d.starts, startOf: d.startOf });
    const alone = treeCase({ manifest: d.control, starts: d.starts, startOf: d.startOf });
    others.push(control, alone);
    const verdict = summarize(await compareAll(control.paths, false, undefined, { holdings: true }));
    if (verdict.status !== "PASS") return `against the control tree: ${verdict.status} ${verdict.note}`;
    const [set, without] = [ourAnswers(written.paths), ourAnswers(alone.paths)];
    const differs = Object.keys(set).find((method) => set[method] !== without[method]);
    return differs ? `${differs}() differs between the set and the control tree` : null;
  } finally {
    for (const t of [written, ...others]) t.dispose();
  }
}

/** Check every difference, print them as compare.ts prints cases, with their own summary line. */
export async function runDifferences(quiet: boolean, only = ""): Promise<void> {
  let [pass, fail] = [0, 0];
  for (const d of differences()) {
    const name = `include difference ${d.name}`;
    if (!name.includes(only)) continue;
    const wrong = await checkDifference(d).catch((error: unknown) => String(error));
    if (wrong === null) pass++;
    else fail++;
    if (wrong !== null || !quiet) console.log(`${wrong === null ? "PASS" : "FAIL"} ${name}${wrong === null ? "" : `  ${wrong}`}`);
  }
  console.log(`\ninclude differences: ${pass} pass, ${fail} fail (approved rules, both sides asserted)`);
  if (fail > 0) process.exitCode = 1;
}
