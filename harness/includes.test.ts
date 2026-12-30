// bun test harness/includes.test.ts (needs hledger and the wasm built into pkg/)
// The harness's own checks of include trees: paths are compared whole, and the control trees and differences can fail.
import { describe, expect, test } from "bun:test";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { blankLines, loadCase, relativeName, replaceLines, saveCase, treeCase } from "./include-tree.ts";
import { treeGenerator } from "./includes-fuzz.ts";
import { checkDifference, differences } from "./includes.ts";
import { compareAll, compareRejection, diffTransactions, firstHledgerError, summarize, type Transaction } from "./lib.ts";

const txn = (description: string) => `2026-04-08 ${description}\n    a  1 EUR\n    b\n`;

/** Two files of one basename with one text: only their paths tell their rows apart. */
const twins = (first: string, second: string) => [
  { name: "main.journal", text: `include ${first}/part.journal\ninclude ${second}/part.journal\n` },
  { name: "left/part.journal", text: txn("Same") },
  { name: "right/part.journal", text: txn("Same") },
];

const row = (file: string): Transaction => ({ date: "2026-04-08", status: "", description: "Same", comment: "", source: { file, line: 1 }, postings: [] });

describe("paths are compared whole", () => {
  test("two files of one basename are told apart, which a basename comparison cannot do", () => {
    const made = treeCase({ manifest: twins("left", "right"), starts: ["main.journal"] });
    try {
      const { name } = made.paths.layout as NonNullable<typeof made.paths.layout>;
      const theirs = [row(join(made.root, "left/part.journal"))];
      expect(diffTransactions(theirs, [row("left/part.journal")], false, name)).toBeNull();
      expect(diffTransactions(theirs, [row("right/part.journal")], false, name)).toContain("source.file");
      // The default of a flat case is the basename, under which the two are one.
      expect(diffTransactions(theirs, [row("right/part.journal")], false)).toBeNull();

      const finding = { code: "parse-error", severity: "error" as const, file: "right/part.journal", line: 1, message: "Invalid posting", details: {} };
      const first = { file: "left/part.journal", line: 1 };
      expect(compareRejection({ message: "", first }, [finding], name).status).toBe("FAIL");
      // A flat case names the reference's file by its basename too, under which the wrong file passes.
      expect(compareRejection({ message: "", first: { file: "part.journal", line: 1 } }, [finding]).status).toBe("PASS");
    } finally {
      made.dispose();
    }
  });

  test("a tree whose reference reads the twins in the other order fails", async () => {
    const same = treeCase({ manifest: twins("left", "right"), starts: ["main.journal"] });
    const swapped = treeCase({ manifest: twins("left", "right"), reference: twins("right", "left"), starts: ["main.journal"] });
    try {
      expect(summarize(await compareAll(same.paths)).status).toBe("PASS");
      const verdict = summarize(await compareAll(swapped.paths));
      expect(verdict.status).toBe("FAIL");
      expect(verdict.note).toContain('hledger="right/part.journal" ours="left/part.journal"');
    } finally {
      same.dispose();
      swapped.dispose();
    }
  });

  test("only the temporary prefix is stripped, and . and .. are worked out", () => {
    expect(relativeName("/t/tree", "/t/tree/a/b/../c.journal")).toBe("a/c.journal");
    expect(relativeName("/t/tree", "/t/tree/../out/x.journal")).toBe("../out/x.journal");
    expect(relativeName("/t/tree", "/t/treehouse/x.journal")).toBe("/t/treehouse/x.journal");
    // Ours is relative already and is left as it is.
    expect(relativeName("/t/tree", "a/../b.journal")).toBe("a/../b.journal");
  });

  test("the first error of an included file comes after the chain of files", () => {
    const stderr = "hledger: Error: in file included from /t/main.journal,\nin file included from /t/a/b.journal,\n/t/a/c.journal:7:1:\n  |\n";
    expect(firstHledgerError(stderr, (path) => relativeName("/t", path))).toEqual({ file: "a/c.journal", line: 7 });
  });
});

describe("trees on disk", () => {
  test("files are written with their directories, a climbing one beside the tree, and all are removed", () => {
    const files = [
      { name: "a/b/c.journal", text: "x\n" },
      { name: "../beside.journal", text: "y\n" },
    ];
    const made = treeCase({ manifest: files, starts: ["a/b/c.journal"] });
    expect(readFileSync(join(made.root, "a/b/c.journal"), "utf8")).toBe("x\n");
    expect(existsSync(join(made.root, "../beside.journal"))).toBe(true);
    made.dispose();
    expect(existsSync(made.root)).toBe(false);
  });

  test("a saved case is loaded back as it was", () => {
    const dir = mkdtempSync(join(tmpdir(), "ledgermill-saved-"));
    const saved = {
      manifest: [{ name: "a/b.journal", text: "x\n" }],
      reference: [
        { name: "a/b.journal", text: "y\n" },
        { name: "a/.control1.journal", text: "z\n" },
      ],
      starts: ["a/b.journal"],
      startOf: {},
    };
    saveCase(dir, saved, "note");
    expect(loadCase(dir)).toEqual(saved);
    rmSync(dir, { recursive: true, force: true });
  });

  test("a file stands where the start of its tree is listed", () => {
    const manifest = ["child.journal", "other.journal", "main.journal"].map((name) => ({ name, text: "" }));
    const made = treeCase({ manifest, starts: ["other.journal", "main.journal"], startOf: { "child.journal": "main.journal" } });
    const { position } = made.paths.layout as NonNullable<typeof made.paths.layout>;
    expect([position("child.journal"), position("other.journal"), position(join(made.root, "child.journal"))]).toEqual([2, 1, 2]);
    made.dispose();
  });

  test("blanking and replacing lines keeps every other line where it was", () => {
    expect(blankLines("a\r\nb\r\nc\n", [2])).toBe("a\r\n\r\nc\n");
    expect(replaceLines("a\nb\n", new Map([[1, "include x"]]))).toBe("include x\nb\n");
  });
});

test("the same seed gives the same trees", () => {
  const trees = (seed: number) => {
    const next = treeGenerator(seed);
    return Array.from({ length: 20 }, next);
  };
  expect(trees(7)).toEqual(trees(7));
  expect(trees(8)).not.toEqual(trees(7));
});

test("a partly repeated wildcard preserves the first error of an include cycle", async () => {
  const next = treeGenerator(227);
  next();
  next();
  const tree = next();
  expect(tree.invalid).toBe("cycle");

  const made = treeCase(tree);
  try {
    const { raw } = await compareAll(made.paths);
    expect(raw).toEqual({ status: "PASS", note: "both fail, same first error" });
  } finally {
    made.dispose();
  }
});

describe("the approved differences", () => {
  const [repeats] = differences();
  if (!repeats) throw new Error("no differences");
  const self = differences().find((d) => d.name === "self include");
  if (!self) throw new Error("no self include");

  test("a wrong expectation of either side fails", async () => {
    expect(await checkDifference(repeats)).toBeNull();
    expect(await checkDifference({ ...repeats, hledger: repeats.ours })).toContain("hledger: expected");
    expect(await checkDifference({ ...self, ours: self.hledger })).toContain("ours: expected");
  });

  test("a control tree that drops more than the repeats fails", async () => {
    // Blanking the first include too leaves only the parent's row.
    const control = repeats.files.map((f) => (f.name === "main.journal" ? { name: f.name, text: blankLines(f.text, [1, 7, 8]) } : f));
    expect(await checkDifference({ ...repeats, control })).toContain("against the control tree: FAIL");
  });
});
