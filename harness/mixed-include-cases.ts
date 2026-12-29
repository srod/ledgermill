// Sets that hold an hledger include tree and a Beancount one (spec/includes.md). Both keep the accounts `Assets:Stock` and
// `Assets:Cash`, so their holdings are summed, and both have entries on the same days, so the manifest order shows.
import type { BeanTree, BrokenRows } from "./bean-includes.ts";
import type { TreeFile } from "./include-tree.ts";
import type { Finding } from "./lib.ts";

const file = (name: string, lines: string[]): TreeFile => ({ name, text: `${lines.join("\n")}\n` });

const hledger = [
  file("main.journal", [
    "P 2034-05-02 ITEM 12 EUR",
    "include branch/entry.journal",
    "",
    "2034-05-02 Main cash",
    "    Assets:Cash  -3 EUR",
    "    Equity:Float",
    "include parts/*.journal",
  ]),
  file("branch/entry.journal", ["include ./deep/part.journal", "2034-05-02 Branch purchase", "    Assets:Stock  2 ITEM @ 9 EUR", "    Assets:Cash"]),
  file("branch/deep/part.journal", ["P 2034-05-02 ITEM 13 EUR", "2034-05-03 Deep cash", "    Assets:Cash  7 EUR", "    Equity:Float"]),
  file("parts/a.journal", ["2034-05-02 A match", "    Assets:Cash  1 EUR", "    Equity:Float", "P 2034-05-03 ITEM 14 EUR"]),
  file("parts/z.journal", ["2034-05-03 Z match", "    Assets:Stock  1 ITEM @ 11 EUR", "    Assets:Cash"]),
];

const purchase = (label: string, date: string, units: number, cost: number) => [
  `${date} * "${label}"`,
  `  Assets:Stock  ${units} ITEM {${cost} EUR}`,
  "  Assets:Cash",
];
const beanMain = [
  "2034-05-01 open Assets:Stock ITEM",
  "2034-05-01 open Assets:Cash EUR",
  "2034-05-01 open Equity:Float",
  'include "branch/entry.bean"',
  '2034-05-02 * "Main receipt"',
  "  Assets:Cash  5 EUR",
  "  Equity:Float",
  "2034-05-04 balance Assets:Stock  4 ITEM",
];
// The wildcard comes last, so that the control's literal includes move no entry.
const beancount = [
  file("main.bean", [...beanMain, 'include "parts/*.bean"']),
  file("branch/entry.bean", ['include "deep/part.bean"', ...purchase("Branch purchase", "2034-05-02", 1, 7)]),
  file("branch/deep/part.bean", ["2034-05-02 price ITEM  15 EUR", ...purchase("Deep purchase", "2034-05-03", 1, 8)]),
  file("parts/a.bean", ["2034-05-02 price ITEM  16 EUR", ...purchase("A match", "2034-05-02", 1, 10)]),
  file("parts/z.bean", ["2034-05-02 price ITEM  17 EUR", ...purchase("Z match", "2034-05-03", 1, 6)]),
];

/** Children before their parents, the two trees between each other. */
const order = [
  "branch/deep/part.bean", "parts/z.journal", "parts/z.bean", "branch/deep/part.journal", "branch/entry.journal",
  "branch/entry.bean", "main.journal", "parts/a.journal", "parts/a.bean", "main.bean",
];

/** The literal includes of the wildcard's matches, in manifest order. */
const control = (manifest: string[]): BeanTree["control"] => ({
  edits: { "main.bean": `${[...beanMain, ...manifest.filter((n) => /^parts\/.*\.bean$/.test(n)).map((n) => `include "${n}"`)].join("\n")}\n` },
});

const names = (files: TreeFile[]) => new Set(files.map((f) => f.name));
const beanOrder = (manifest: string[]) => manifest.filter((n) => names(beancount).has(n));
const beanFiles = (files: TreeFile[], manifest: string[]) => beanOrder(manifest).map((n) => files.find((f) => f.name === n) as TreeFile);
const shared = ["Assets:Cash EUR", "Assets:Stock ITEM", "Equity:Float EUR"];

/** `file` with `line` added at its end, and the number of that line. */
function added(files: TreeFile[], name: string, line: string): { files: TreeFile[]; at: number } {
  let at = 0;
  const out = files.map((f) => {
    if (f.name !== name) return f;
    at = f.text.split("\n").length;
    return { name, text: `${f.text}${line}\n` };
  });
  if (!at) throw new Error(`no file ${name}`);
  return { files: out, at };
}

const finding = (code: string, file: string, line: number, path: string): Pick<Finding, "code" | "file" | "line" | "details"> => ({
  code, file, line, details: { path },
});

function validCases(): BeanTree[] {
  // Where the prices of each tree land depends on which of the two starts is listed first.
  const hledgerPrices = ["main.journal:1", "branch/deep/part.journal:1"];
  const later = "parts/a.journal:4";
  return [
    {
      name: "mixed-shared", manifest: order, prices: [
        "branch/deep/part.bean:1", "parts/z.bean:1", ...hledgerPrices, "parts/a.bean:1", later,
      ],
    },
    {
      name: "mixed-shared-reversed", manifest: order.toReversed(), prices: [
        "parts/a.bean:1", ...hledgerPrices, "parts/z.bean:1", "branch/deep/part.bean:1", later,
      ],
    },
  ].map(({ name, manifest, prices }) => ({
    name, main: "main.bean", files: beanFiles(beancount, manifest), control: control(manifest),
    mixed: { main: "main.journal", files: hledger, order: manifest, shared, prices },
  }));
}

/** The broken include is skipped and the rest is read, by date and then in the order read (spec/includes.md). */
const readOfBroken: BrokenRows = {
  rows: [
    "branch/entry.journal:2 Branch purchase", "main.journal:4 Main cash", "parts/a.journal:1 A match",
    "branch/deep/part.journal:2 Deep cash", "parts/z.journal:1 Z match",
  ],
  postings: 10,
  units: ["Assets:Cash -24 EUR", "Assets:Stock 3 ITEM", "Equity:Float -5 EUR"],
};

/** The hledger tree is broken, the Beancount one is valid. */
function brokenHledger(): BeanTree[] {
  const cases = [
    { name: "missing", at: "branch/entry.journal", target: "absent.journal", code: "include-not-found" },
    // hledger reads the file outside: the approved difference.
    { name: "outside", at: "branch/entry.journal", target: "../../outside.journal", code: "include-outside-set" },
    { name: "cycle", at: "branch/deep/part.journal", target: "../entry.journal", code: "include-cycle" },
  ];
  return cases.map(({ name, at, target, code }) => {
    const broken = added(hledger, at, `include ${target}`);
    const outside = [file("../outside.journal", ["2034-05-02 Outside", "    Assets:Cash  100 EUR", "    Equity:Float"])];
    return {
      name: `mixed-hledger-${name}`, main: "main.bean", files: beanFiles(beancount, order), control: control(order),
      mixed: {
        main: "main.journal", files: broken.files, order, shared,
        broken: {
          hledger: name === "outside"
            ? [
              "branch/entry.journal:2 Branch purchase", "../outside.journal:1 Outside", "main.journal:4 Main cash",
              "parts/a.journal:1 A match", "branch/deep/part.journal:2 Deep cash", "parts/z.journal:1 Z match",
            ]
            : [`error ${at}:${broken.at}`],
          finding: finding(code, at, broken.at, target),
          ours: readOfBroken,
          ...(name === "outside" ? { outside } : {}),
        },
      },
    };
  });
}

/** The Beancount tree is broken, the hledger one is valid. */
function brokenBeancount(): BeanTree[] {
  const cases = [
    { name: "missing", at: "branch/entry.bean", target: "absent.bean", code: "include-not-found", diagnostics: ['<load>:0: File glob "absent.bean" does not match any files'] },
    // The reference reads the file outside: the approved difference.
    { name: "outside", at: "branch/entry.bean", target: "../../outside.bean", code: "include-outside-set", diagnostics: [] },
    { name: "cycle", at: "branch/deep/part.bean", target: "../entry.bean", code: "include-cycle", diagnostics: ['<load>:0: Duplicate filename parsed: "branch/entry.bean"'] },
  ];
  return cases.map(({ name, at, target, code, diagnostics }) => {
    const broken = added(beancount, at, `include "${target}"`);
    const manifest = beanFiles(broken.files, order);
    const outside = file("../outside.bean", ['2034-05-02 * "Outside"', "  Assets:Cash  100 EUR", "  Equity:Float"]);
    return {
      name: `mixed-beancount-${name}`, main: "main.bean",
      files: name === "outside" ? [...manifest, outside] : manifest, manifest: manifest.map((f) => f.name),
      raw: { diagnostics }, findings: [finding(code, at, broken.at, target)], refused: true,
      mixed: { main: "main.journal", files: hledger, order },
    };
  });
}

export const mixedIncludeTrees = (): BeanTree[] => [...validCases(), ...brokenHledger(), ...brokenBeancount()];
