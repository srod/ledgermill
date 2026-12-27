// A case that is a tree: files with relative paths in directories. The engine is given them as a set under those paths; the
// reference tool runs on the start files only, in a real directory holding the same tree. Nothing here knows a format: the
// hledger side is includes.ts, and a Beancount side can use the same functions (spec/includes.md, "How to compare").
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, isAbsolute, join, posix } from "node:path";

/** A file of a tree: its path inside the set, with `/`, and its text. */
export type TreeFile = { name: string; text: string };

/**
 * What a comparison needs to know about the files of a case, whether they are a tree or flat. `manifest` is what the engine is
 * given, in order; `reference` what the reference tool finds on disk (the same, or a control tree).
 */
export type Layout = {
  manifest: TreeFile[];
  reference: TreeFile[];
  /** The name a path is compared by, the reference's (absolute) or ours. */
  name(path: string): string;
  /** Where the tree of `file` stands in the manifest: the position of its start. -1 when unknown. */
  position(file: string): number;
  /** Report `path` (a copy the harness wrote elsewhere) as the file `name`. */
  alias(path: string, name: string): void;
};

/** The paths the reference is run on, in the order of the manifest; `layout` is set for a tree. */
export type CasePaths = string[] & { layout?: Layout };

/** `./` and `x/..` taken out of a path, by its text alone. */
export const normalisePath = (path: string): string => posix.normalize(path).replace(/^\.\//, "");

/**
 * The name of a path under `root`: the temporary prefix stripped and nothing else, then `.` and `..` worked out. A path that
 * is not under `root` (a relative one, ours; or one the reference reached outside the tree) is returned as it is.
 */
export function relativeName(root: string, path: string): string {
  if (!isAbsolute(path) || !path.startsWith(`${root}/`)) return path;
  return normalisePath(path.slice(root.length + 1));
}

/** The files as `load()` takes them, under their names in the set, in order. */
export const manifestJson = (files: TreeFile[]): string => JSON.stringify(files.map((f) => ({ name: f.name, content: f.text })));

/** Write the files under `root` with their directories. */
export function writeTree(root: string, files: TreeFile[]): void {
  for (const f of files) {
    const path = join(root, f.name);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, f.text);
  }
}

/** `text` with the lines `replacements` names (from 1) replaced, their line endings kept: no other line moves. */
export function replaceLines(text: string, replacements: ReadonlyMap<number, string>): string {
  return text
    .split("\n")
    .map((line, i) => {
      const next = replacements.get(i + 1);
      return next === undefined ? line : `${next}${line.endsWith("\r") ? "\r" : ""}`;
    })
    .join("\n");
}

/** `text` with the lines given (from 1) left empty: the control tree of a directive that must count once. */
export const blankLines = (text: string, lines: number[]): string => replaceLines(text, new Map(lines.map((n) => [n, ""])));

/** What a case is made of, as `treeCase` takes it. */
export type CaseFiles = { manifest: TreeFile[]; reference?: TreeFile[]; starts: string[]; startOf?: Record<string, string> };

/**
 * Keep a case in `dir` to run it again: the set under `set/`, the tree the reference reads under `reference/`, and
 * `case.json` with their order and the starts.
 */
export function saveCase(dir: string, { manifest, reference = manifest, starts, startOf = {} }: CaseFiles, note: string): void {
  // One level down, as `treeCase` writes it: a reference file may climb out of its tree.
  writeTree(join(dir, "set"), manifest);
  writeTree(join(dir, "reference", "tree"), reference);
  const names = (files: TreeFile[]) => files.map((f) => f.name);
  writeFileSync(join(dir, "case.json"), `${JSON.stringify({ note, manifest: names(manifest), reference: names(reference), starts, startOf }, null, 2)}\n`);
}

/** Whether `dir` holds a case `saveCase` wrote. */
export const isSavedCase = (dir: string): boolean => existsSync(join(dir, "case.json"));

/** The case `saveCase` wrote, with the files as they are now (so that one can be cut down by hand). */
export function loadCase(dir: string): CaseFiles {
  const saved = JSON.parse(readFileSync(join(dir, "case.json"), "utf8")) as { manifest: string[]; reference: string[]; starts: string[]; startOf: Record<string, string> };
  const read = (under: string, names: string[]) => names.map((name) => ({ name, text: readFileSync(join(dir, under, name), "utf8") }));
  return { manifest: read("set", saved.manifest), reference: read("reference/tree", saved.reference), starts: saved.starts, startOf: saved.startOf };
}

export type TreeCase = {
  /** The reference's start files on disk, in manifest order; pass them to the comparisons. */
  paths: CasePaths;
  /** The directory that holds the reference tree. */
  root: string;
  dispose(): void;
};

/**
 * Write the reference tree of a case and describe it. `manifest` is what the engine gets; `reference` (default: the same) is
 * written to disk; `starts` are the files the reference is run on. `startOf` gives the start whose tree a file is read in,
 * for the files that are not starts themselves (it matters when ledgers of two formats are merged).
 */
export function treeCase({ manifest, reference = manifest, starts, startOf = {} }: CaseFiles): TreeCase {
  // The reference tools report resolved paths, and the temporary directory is a link on macOS.
  const holder = realpathSync(mkdtempSync(join(tmpdir(), "ledgermill-tree-")));
  // One level down, so that a target that climbs out of the tree still stays inside `holder`.
  const root = join(holder, "tree");
  mkdirSync(root);
  writeTree(root, reference);
  const aliases = new Map<string, string>();
  const name = (path: string): string => aliases.get(path) ?? relativeName(root, path);
  const order = manifest.map((f) => f.name);
  const position = (file: string): number => {
    const own = name(file);
    return order.indexOf(startOf[own] ?? own);
  };
  const paths: CasePaths = starts.map((s) => join(root, s));
  paths.layout = { manifest, reference, name, position, alias: (path, as) => aliases.set(path, as) };
  return { paths, root, dispose: () => rmSync(holder, { recursive: true, force: true }) };
}
