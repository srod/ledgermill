import { readFileSync } from "node:fs";
import { join } from "node:path";
import { compareBeanTree, type BeanTree } from "./bean-includes.ts";
import { blankLines } from "./include-tree.ts";
import { countsLine, counts as newCounts, count as countVerdict, type Finding } from "./lib.ts";
import { mixedIncludeTrees } from "./mixed-include-cases.ts";

const PROBES = join(import.meta.dir, "../spec/beancount/probes/includes");
const SEVERAL_FILES = join(PROBES, "../several-files");
const severalFile = (name: string) => file(name, readFileSync(join(SEVERAL_FILES, name), "utf8"));
const HLEDGER_ORDER = join(import.meta.dir, "../spec/hledger/probes/includes/order");
const file = (name: string, text: string) => ({ name, text });
const probe = (dir: string, name: string) => file(name, readFileSync(join(PROBES, dir, name), "utf8"));
function tree(dir: string, names: string[], rest: Partial<BeanTree> = {}): BeanTree {
  return { name: dir, main: "main.bean", files: names.map((name) => probe(dir, name)), ...rest };
}
const include = (target: string) => `include "${target}"\n`;
const duplicate = (name: string) => `<load>:0: Duplicate filename parsed: "${name}"`;
const missing = (target: string) => `<load>:0: File glob "${target}" does not match any files`;
const finding = (code: string, file: string, line: number, details: Finding["details"]) => ({ code, file, line, details });
const opens = `2034-05-01 open Assets:Cash\n2034-05-01 open Equity:Float\n`;
const receipt = (label: string, amount = 1) => `2034-05-02 * "${label}"\n  Assets:Cash  ${amount} EUR\n  Equity:Float\n`;
const posted = (line: number, account: string, amount: number, contra = `Equity:${account}`) => [
  `${line + 1} Assets:${account} ${amount} EUR`, `${line + 2} ${contra} ${-amount} EUR`,
];
const settingsError = [
  'activity.bean:9: Ambiguous matches for "-1 ITEM {}": 1 ITEM {10 EUR, 2034-05-02}, 1 ITEM {14 EUR, 2034-05-03}',
  "activity.bean:12: Invalid reference to unknown account 'Expenses:Repairs'",
];
const settingsFindings = [
  finding("booking-error", "activity.bean", 9, { reason: "ambiguous-lot-match" }),
  finding("account-not-open", "activity.bean", 12, { account: "Expenses:Repairs", reason: "never-opened" }),
];
const activity = ["activity.bean:3 First compass", "activity.bean:6 Second compass", "activity.bean:9 Sell compass", "activity.bean:12 Plugin should open these"];

function closeTreeProbes(): BeanTree[] {
  return ["close-tree-root", "close-tree-root-off"].map((name): BeanTree => {
    const main = `${name}.beancount`;
    const child = "close-tree-included.beancount";
    const inactive = name === "close-tree-root" ? [
      { file: child, line: 8, account: "Assets:Gallery:Prints" },
      { file: main, line: 9, account: "Assets:Archive:Ledger" },
    ] : [];
    return {
      name, main,
      files: [child, main].map(severalFile),
      raw: {
        diagnostics: inactive.map(({ file, line, account }) => `${file}:${line}: Invalid reference to inactive account '${account}'`),
        walk: [`${child}:8 Register new inventory`, `${main}:9 Register archival stock`],
        receipts: [
          ["9 Assets:Gallery:Prints 6 USD", "10 Equity:Seed -6 USD"],
          ["10 Assets:Archive:Ledger 2 USD", "11 Equity:Seed -2 USD"],
        ],
      },
      findings: inactive.map(({ file, line, account }) => finding("account-not-open", file, line, { account, reason: "closed" })),
    };
  });
}

function checkClosingProbes(): BeanTree[] {
  return ["check-closing-root", "check-closing-root-off"].map((name): BeanTree => {
    const main = `${name}.beancount`;
    const child = "check-closing-included.beancount";
    const enabled = name === "check-closing-root";
    return {
      name, main,
      files: [child, main].map(severalFile),
      raw: {
        diagnostics: enabled ? ["<check_closing>:0: Balance failed for 'Assets:Parcel': expected 0 USD != accumulated 5 USD (5 too much)"] : [],
        walk: [`${child}:3 Mark the account in the included journal`, `${main}:6 Part of the marked account balance is in the root`],
      },
      findings: enabled ? [finding("assertion-failed", "<check_closing>", 0, {
        account: "Assets:Parcel", accumulated: "5", currency: "USD", difference: "5", expected: "0",
      })] : [],
    };
  });
}

function fixedTrees(): BeanTree[] {
  const shared = ["right/branch.bean", "bolt.bean", "main.bean", "left/branch.bean"];
  const settings = ["activity.bean", "root-main.bean", "child-main.bean", "settings.bean"];
  const wildcard = ["parts/a.bean:1 A match", "parts/z.bean:1 Z match"];
  const purchase = (name: string, label: string, amount: number) => file(name,
    `\n2034-05-02 * "${label}"\n  Assets:Compass  1 ITEM {${amount} EUR}\n  Assets:Reserve\n`);
  const price = (rate: number) => `2034-05-01 price ITEM  ${rate} EUR\n`;
  const start = include("first.bean") + price(10) + `2034-05-01 open Assets:Stock ITEM\n2034-05-01 open Assets:Cash EUR\n` +
    `2034-05-02 * "Valued after both starts"\n  Assets:Stock  1 ITEM {11 EUR}\n  Assets:Cash\n`;
  return [
    tree("order", ["branch/deep/middle.bean", "branch/z-first.bean", "main.bean", "a-sibling.bean"], { raw: { walk: [
      "branch/deep/middle.bean:9 Nested earlier date", "a-sibling.bean:1 Sibling earlier line", "main.bean:5 Main before includes",
      "branch/z-first.bean:5 First child tie", "a-sibling.bean:5 Sibling tie", "branch/deep/middle.bean:5 Nested tie", "main.bean:11 Main after includes",
    ] } }),
    tree("order", ["branch/deep/middle.bean", "branch/z-first.bean", "main.bean", "a-sibling.bean"], {
      name: "mixed-order", mixed: {
        main: "main.journal",
        files: ["branch/deep/part.journal", "branch/entry.journal", "main.journal"].map((name) => file(name, readFileSync(join(HLEDGER_ORDER, name), "utf8"))),
        order: ["branch/deep/middle.bean", "branch/deep/part.journal", "branch/z-first.bean", "branch/entry.journal", "main.bean", "main.journal", "a-sibling.bean"],
      },
    }),
    tree("scope", ["child.bean", "main.bean"]),
    tree("scope", ["names-child.bean", "names-main.bean"], { name: "file-local-names", main: "names-main.bean" }),
    tree("controls", settings.slice(0, 2), { name: "root-settings", main: "root-main.bean", raw: { walk: activity } }),
    tree("controls", ["settings.bean", "activity.bean", "child-main.bean"], {
      name: "child-settings", main: "child-main.bean", raw: { diagnostics: settingsError, walk: activity },
      findings: settingsFindings, unbooked: activity[2],
    }),
    ...[false, true].map((reverse): BeanTree => {
      const [main, later] = reverse ? ["child-main.bean", "root-main.bean"] : ["root-main.bean", "child-main.bean"];
      return tree("controls", ["activity.bean", main, later, "settings.bean"], {
        name: reverse ? "multiple-starts-child-first" : "multiple-starts-root-first", main,
        raw: {
          diagnostics: [duplicate("activity.bean"), ...(reverse ? settingsError : [])], walk: activity,
          // Both mains are independent starts in the set. The CLI has only one entry point.
          edits: { [main]: probe("controls", main).text + include(later) },
        },
        ...(reverse ? { findings: settingsFindings, unbooked: activity[2] } : {}),
        control: {
          edits: { "settings.bean": blankLines(probe("controls", "settings.bean").text, [3]) },
          walk: activity, diagnostics: reverse ? settingsError : [],
        },
      });
    }),
    {
      name: "multiple-starts-price-tie", main: "main.bean", files: [
        file("later-leaf.bean", `\n${price(50)}`),
        file("first.bean", include("deep/part.bean") + price(20)),
        file("deep/part.bean", `\n${price(40)}`),
        file("main.bean", start),
        file("later.bean", include("later-leaf.bean") + price(30)),
      ],
      raw: { edits: { "main.bean": start + include("later.bean") } },
    },
    tree("findings", ["child.bean", "main.bean"], {
      name: "child-balance", raw: { diagnostics: ["child.bean:5: Balance failed for 'Assets:Box': expected 8 EUR != accumulated 5 EUR (3 too little)"] },
      findings: [finding("assertion-failed", "child.bean", 5, { account: "Assets:Box", accumulated: "5", currency: "EUR", difference: "-3", expected: "8" })],
    }),
    ...closeTreeProbes(),
    ...checkClosingProbes(),
    ...["leafonly-root", "leafonly-root-off"].map((name): BeanTree => {
      const main = `${name}.beancount`;
      const child = "leafonly-included.beancount";
      const enabled = name === "leafonly-root";
      const offenses = enabled ? [
        { file: child, line: 3, account: "Assets:Other" },
        { file: main, line: 4, account: "Assets:Root" },
      ] : [];
      const rootTxn = enabled ? 8 : 7;
      return {
        name, main,
        files: [child, main].map(severalFile),
        raw: {
          diagnostics: offenses.map(({ file, line, account }) => `${file}:${line}: Non-leaf account '${account}' has postings on it`),
          walk: [`${child}:6 Included-file parent`, `${main}:${rootTxn} Root-file parent`],
          receipts: [
            ["7 Assets:Other 1 USD", "8 Assets:Root:Child -1 USD"],
            [`${rootTxn + 1} Assets:Root 1 USD`, `${rootTxn + 2} Equity:Offset -1 USD`],
          ],
        },
        findings: offenses.map(({ file, line, account }) => ({
          ...finding("non-leaf-account", file, line, { account }),
          message: `The non-leaf account ${account} is used directly.`,
        })),
      };
    }),
    {
      name: "leafonly-tie", main: "leafonly-tie-root.beancount",
      files: ["leafonly-tie-a-second.beancount", "leafonly-tie-z-first.beancount", "leafonly-tie-root.beancount"].map(severalFile),
      raw: { diagnostics: [
        "leafonly-tie-a-second.beancount:4: Non-leaf account 'Assets:Date' has postings on it",
        "leafonly-tie-a-second.beancount:2: Non-leaf account 'Assets:Line' has postings on it",
        "leafonly-tie-z-first.beancount:1: Non-leaf account 'Assets:Tie' has postings on it",
        "leafonly-tie-a-second.beancount:1: Duplicate open directive for Assets:Tie",
        "leafonly-tie-z-first.beancount:4: Duplicate open directive for Assets:Line",
        "leafonly-tie-z-first.beancount:2: Duplicate open directive for Assets:Date",
      ] },
      findings: [
        finding("non-leaf-account", "leafonly-tie-a-second.beancount", 4, { account: "Assets:Date" }),
        finding("non-leaf-account", "leafonly-tie-a-second.beancount", 2, { account: "Assets:Line" }),
        finding("non-leaf-account", "leafonly-tie-z-first.beancount", 1, { account: "Assets:Tie" }),
        finding("duplicate-open", "leafonly-tie-a-second.beancount", 1, { account: "Assets:Tie" }),
        finding("duplicate-open", "leafonly-tie-z-first.beancount", 4, { account: "Assets:Line" }),
        finding("duplicate-open", "leafonly-tie-z-first.beancount", 2, { account: "Assets:Date" }),
      ],
    },
    tree("findings/parse", ["child.bean", "main.bean"], {
      name: "child-parse", raw: { diagnostics: ["child.bean:2: Invalid token: 'nonsense'"], walk: [], receipts: [] }, refused: true,
      findings: [finding("parse-error", "child.bean", 2, { reason: "found 'nonsense' expected transaction, directive, or end of input" })],
    }),
    tree("repeats", ["ticket.bean", "main.bean"], {
      raw: { diagnostics: [duplicate("ticket.bean"), duplicate("ticket.bean")], walk: ["ticket.bean:1 One ticket"] },
      control: { edits: { "main.bean": blankLines(probe("repeats", "main.bean").text, [4, 5]) } },
    }),
    tree("shared", shared, {
      raw: { diagnostics: [duplicate("bolt.bean")], walk: ["bolt.bean:1 Shared bolt", "left/branch.bean:3 Left branch", "right/branch.bean:3 Right branch"] },
      control: { edits: { "right/branch.bean": blankLines(probe("shared", "right/branch.bean").text, [1]) } },
    }),
    ...([ ["missing", "absent.bean", "missing literal"], ["empty-glob", "absent-*.bean", "empty glob"] ] as const).map(([dir, path, description]) => tree(dir, ["main.bean"], {
      raw: { diagnostics: [missing(path)], walk: [`main.bean:5 Main survives ${description}`], receipts: [posted(5, "Tray", 2)] },
      findings: [finding("include-not-found", "main.bean", 3, { path })], refused: true,
    })),
    ...[false, true].map((nested): BeanTree => {
      const main = nested ? "supplied/main.bean" : "main.bean";
      const outside = nested ? "outside/receipt.bean" : "../outside/receipt.bean";
      return {
        name: nested ? "inside-root-not-supplied" : "out-of-set", main, manifest: [main],
        files: [file(main, probe("out-of-set", "supplied/main.bean").text), file(outside, probe("out-of-set", "outside/receipt.bean").text)],
        raw: { walk: [`${main}:4 Supplied parcel`, `${outside}:1 Outside parcel`], receipts: [posted(4, "Parcel", 2), posted(1, "Parcel", 8)] },
        findings: [finding(nested ? "include-not-found" : "include-outside-set", main, 7, { path: "../outside/receipt.bean" })], refused: true,
      };
    }),
    tree("rooted-cycle", ["second.bean", "main.bean", "first.bean"], {
      raw: { diagnostics: [duplicate("first.bean")], walk: ["first.bean:3 First link", "second.bean:3 Second link"], receipts: [posted(3, "Links", 1), posted(3, "Links", 2)] },
      findings: [finding("include-cycle", "second.bean", 1, { path: "first.bean" })], refused: true,
    }),
    ...[false, true].map((disconnected) => {
      const t = tree("rootless-cycle", ["main.bean", "peer.bean"], {
        raw: { diagnostics: [duplicate("main.bean")], walk: ["peer.bean:3 Peer link"], receipts: [posted(3, "Links", 1)] },
        findings: [finding("include-cycle", "peer.bean", 1, { path: "main.bean" })], refused: true,
      });
      if (disconnected) t.files.unshift(file("unrelated.bean", `${opens}${receipt("Unrelated valid start")}`));
      return { ...t, name: disconnected ? "disconnected-cycle" : t.name };
    }),
    ...["main.bean", "*.bean"].map((target): BeanTree => ({
      name: target === "*.bean" ? "wildcard-self" : "literal-self", main: "main.bean",
      files: [file("main.bean", `${opens}${include(target)}${receipt("Main only")}`)],
      raw: { diagnostics: [duplicate("main.bean")], walk: ["main.bean:4 Main only"], receipts: [posted(4, "Cash", 1, "Equity:Float")] },
      ...(target === "*.bean" ? { control: { edits: { "main.bean": `${opens}\n${receipt("Main only")}` } } } : {
        findings: [finding("include-cycle", "main.bean", 3, { path: target })], refused: true,
      }),
    })),
    ...[false, true].map((reverse) => {
      const [first, second] = reverse ? ["parts/z.bean", "parts/a.bean"] : ["parts/a.bean", "parts/z.bean"];
      return tree("wildcard", [first, "main.bean", second], {
        name: reverse ? "wildcard-z-a" : "wildcard-a-z", raw: { walk: wildcard, unordered: true },
        control: { edits: { "main.bean": probe("wildcard", "main.bean").text.replace(include("parts/*.bean"), include(first) + include(second)) }, walk: reverse ? wildcard.toReversed() : wildcard },
      });
    }),
    {
      name: "fifo-sibling-before-grandchild", main: "main.bean", files: [
        purchase("branch/deep/part.bean", "Deep purchase", 14),
        file("branch/entry.bean", include("deep/part.bean")),
        file("main.bean", `option "booking_method" "FIFO"\n2034-05-01 open Assets:Compass\n2034-05-01 open Assets:Reserve EUR\n${include("branch/entry.bean")}${include("sibling/part.bean")}2034-05-03 * "Sale"\n  Assets:Compass  -1 ITEM {}\n  Assets:Reserve\n2034-05-03 price ITEM  20 EUR\n`),
        purchase("sibling/part.bean", "Sibling purchase", 10),
      ],
      raw: { walk: ["sibling/part.bean:2 Sibling purchase", "branch/deep/part.bean:2 Deep purchase", "main.bean:6 Sale"] },
    },
    ...spellingCases(),
  ];
}

function spellingCases(): BeanTree[] {
  const spacing = ["double", "tab", "comment", "bang"].map((kind) => tree("spellings", ["room receipt.bean", `${kind}-main.bean`], {
    name: `spelling-${kind}`, main: `${kind}-main.bean`,
    ...(kind === "bang" ? { manifest: ["bang-main.bean"], raw: { walk: [], receipts: [] } } : {}),
  }));
  const paths = [
    [String.raw`quote\"; room.bean`, 'quote"; room.bean'],
    [String.raw`back\\slash.bean`, "back\\slash.bean"],
    [String.raw`plain\q.bean`, "plainq.bean"],
    [String.raw`room\treceipt.bean`, "room\treceipt.bean"],
    ["room\nreceipt.bean", "room\nreceipt.bean"],
    [String.raw`star[*].bean`, "star*.bean"],
  ] as const;
  const files = paths.map(([, name], i) => file(name, receipt(`Escaped receipt ${i}`)));
  const main = file("main.bean", opens + paths.map(([written]) => include(written)).join("") + receipt("After multiline include"));
  const bang = probe("spellings", "bang-main.bean");
  return [...spacing, {
    name: "bang-target-is-an-independent-start", main: bang.name,
    files: [bang, probe("spellings", "room receipt.bean")],
    raw: { edits: { [bang.name]: bang.text + include("room receipt.bean") }, walk: ["room receipt.bean:3 Room receipt"] },
  }, {
    name: "escaped-and-multiline-targets", main: main.name, files: [main, ...files.toReversed()],
    raw: { walk: [...files.map((f, i) => `${f.name}:1 Escaped receipt ${i}`), "main.bean:10 After multiline include"] },
  }, {
    name: "escaped-wildcard", main: "main.bean", files: [
      file("main.bean", opens + include(String.raw`star\*.bean`)),
      file("starfish.bean", receipt("Other star match")), file("star*.bean", receipt("Literal star")),
    ],
    raw: { walk: ["starfish.bean:1 Other star match", "star*.bean:1 Literal star"], unordered: true },
    control: { edits: { "main.bean": opens + include("starfish.bean") + include("star[*].bean") }, walk: ["starfish.bean:1 Other star match", "star*.bean:1 Literal star"] },
  }, tree("spellings", ["indented-main.bean", "room receipt.bean"], {
    name: "indented-include", main: "indented-main.bean", refused: true,
    raw: { diagnostics: ["indented-main.bean:1: syntax error, unexpected INDENT"], walk: ["room receipt.bean:3 Room receipt"], receipts: [posted(3, "Room", 2)] },
    findings: [finding("parse-error", "indented-main.bean", 1, { reason: "include must be a top-level directive with one quoted path" })],
  })];
}

export async function runBeanIncludeCases(only: string | undefined, quiet: boolean): Promise<void> {
  const counts = newCounts();
  for (const tree of [...fixedTrees(), ...mixedIncludeTrees()]) {
    const name = `bean-includes/${tree.name}`;
    if (only !== undefined && !name.includes(only)) continue;
    const verdict = await compareBeanTree(tree);
    countVerdict(counts, verdict);
    if (!quiet || verdict.status !== "PASS") console.log(`${verdict.status} ${name}${verdict.note ? `  ${verdict.note}` : ""}`);
  }
  if (counts.PASS + counts.FAIL > 0) console.log(`\nBeancount include trees: ${countsLine(counts)}`);
  if (counts.FAIL) process.exitCode = 1;
}
