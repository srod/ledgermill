// The include trees of `fuzz.ts --multi`: random hledger trees, alone or next to Beancount files (which include nothing).
// A tree is first built as items per file, then walked as the engine and hledger walk it, which gives the control tree the
// reference reads (spec/includes.md, "How to compare"): a file read before is not named again.
import { mkdirSync } from "node:fs";
import { join, posix } from "node:path";
import { blankLines, type CaseFiles, saveCase, type TreeFile, treeCase } from "./include-tree.ts";
import {
  compareAll,
  compareRejection,
  type Position,
  count as countVerdict,
  counts as newCounts,
  countsLine,
  EXPECTED_SKIPS,
  formatLine,
  type HoldingQuestion,
  layoutOf,
  type Query,
  runHledger,
  runOurs,
  skipReason,
  summarize,
  tallies,
  tally,
  unexpectedSkips,
  type Verdict,
} from "./lib.ts";
import { rng } from "./rng.ts";

type Item =
  /** Lines taken as they are: a directive, a transaction, a comment. */
  | { kind: "text"; lines: string[] }
  /** A directive whose effect holds outside its file, so that a second reading would repeat it. */
  | { kind: "declaration"; lines: string[] }
  | { kind: "include"; keyword: "include" | "!include"; written: string; targets: GenFile[] }
  | Jar
  /** `apply account NAME`, or with no name its end: the walk needs to know which account a jar posting is. */
  | { kind: "apply"; name: string | null };

/** A transaction on `assets:jar`, whose running balance spans files: its figures are worked out once the tree is walked. */
type Jar = { kind: "jar"; date: string; written: string; form: "plain" | "assert" | "assign"; units: number; wrong?: true; text?: string };

type GenFile = {
  name: string;
  items: Item[];
  /** Whether another file may name it: not one that relies on its parent's year. */
  shareable: boolean;
};

export const INVALID = ["missing target", "empty wildcard", "cycle", "escape", "parse error in a child", "failed assertion in a child", "self include"] as const;
export type Invalid = (typeof INVALID)[number];

export type GeneratedTree = {
  manifest: TreeFile[];
  reference: TreeFile[];
  starts: string[];
  startOf: Record<string, string>;
  invalid: Invalid | null;
  /**
   * For a tree hledger stops reading at what is wrong: the set with those lines left empty, so that hledger can be asked
   * about the samples behind it. No line moves.
   */
  repaired: TreeFile[] | null;
  /** For a literal self include, which hledger skips: the finding the set must give. */
  selfAt: string | null;
  shapes: string[];
};

const GROUP_NAMES = ["a", "b", "z", "9", "10", "ab", "B", "part"] as const;
const BASENAMES = ["part", "a", "z", "entry", "main", "9"] as const;
const DIRS = ["", "", "sub", "sub/deep", "other"] as const;
const ACCOUNTS = ["Assets:A", "Assets:B", "Assets:C", "Assets:A:Sub", "Assets:L1"] as const;

const dirOf = (name: string): string => (name.includes("/") ? name.slice(0, name.lastIndexOf("/")) : "");
const byCodePoint = (a: string, b: string): number => Buffer.compare(Buffer.from(a), Buffer.from(b));
const relative = (from: string, to: string): string => posix.relative(`/${dirOf(from)}`, `/${to}`);

export function treeGenerator(seed: number) {
  const r = rng(seed ^ 0x6d2b79f5);
  const int = (n: number) => Math.floor(r() * n);
  const pick = <T>(xs: readonly T[]): T => xs[int(xs.length)] as T;
  const chance = (p: number) => r() < p;

  return function tree(): GeneratedTree {
    const files: GenFile[] = [];
    /** Files built completely: naming one of them again cannot close a cycle. */
    const finished: GenFile[] = [];
    const groups: { dir: string; pattern: string; members: GenFile[] }[] = [];
    const shapes = new Set<string>();
    let serial = 0;
    const invalid: Invalid | null = chance(0.3) ? pick(INVALID) : null;

    const freshName = (dir: string): string => {
      const base = pick(BASENAMES);
      let name = posix.join(dir, `${base}.journal`);
      if (exists(name)) name = posix.join(dir, `${base}${++serial}.journal`);
      return name;
    };
    // Letter case apart too: the reference tree is on disk, and not every file system tells them apart.
    const exists = (name: string) => files.some((f) => f.name.toLowerCase() === name.toLowerCase());
    const newFile = (name: string, more: Partial<GenFile> = {}): GenFile => {
      const file: GenFile = { name, items: [], shareable: true, ...more };
      files.push(file);
      return file;
    };

    const date = (own: { year: boolean }): string => {
      const [month, day] = ["01", `0${1 + int(5)}`];
      return own.year && chance(0.5) ? `${month}/${day}` : `2026-${month}-${day}`;
    };
    const number = () => pick(["1", "4", "12", "1,000", "1.000", "2"]);
    const transaction = (own: { year: boolean }): Item => {
      const c = pick(["EUR", "EUR", "USD", "XX", ""]);
      const account = chance(0.15) ? "al:one" : pick(ACCOUNTS);
      const lines = [`${date(own)} t${++serial}`, `    ${account}  ${chance(0.25) ? "-" : ""}${number()}${c ? ` ${c}` : ""}`];
      if (chance(0.15)) lines.push(`    ${pick(ACCOUNTS)}  ${number()} XX @ 2 EUR`);
      lines.push("    Equity:O");
      return { kind: "text", lines };
    };
    const jar = (own: { year: boolean }): Jar => ({
      kind: "jar",
      date: "",
      written: date(own),
      form: pick(["plain", "plain", "assert", "assert", "assign"]),
      units: int(9) - 3,
    });

    const mark = (): Item => {
      const c = pick(["EUR", "EUR", "USD", "XX"]);
      const sample = pick(["1,000.00", "1.000,00"]);
      shapes.add("commodity");
      return { kind: "declaration", lines: chance(0.3) ? [`commodity ${c}`, `    format ${sample} ${c}`] : [`commodity ${sample} ${c}`] };
    };
    const directive = (own: { year: boolean; applied: number }): Item[] => {
      switch (int(8)) {
        case 0:
          own.year = true;
          shapes.add("Y");
          return [{ kind: "text", lines: [`Y ${pick(["2026", "2027"])}`] }];
        case 1:
          shapes.add("D");
          // `1.00` under `decimal-mark ,` has no mark left on a second reading, which is refused (the raw tree is asked).
          return [{ kind: "text", lines: [`D ${pick(["1.000,00 EUR", "1,000.00 USD", "1.00 XX"])}`] }];
        case 2:
          shapes.add("decimal-mark");
          return [{ kind: "text", lines: [`decimal-mark ${pick([".", ","])}`] }];
        case 3:
          return [mark()];
        case 4:
          shapes.add("alias");
          return [{ kind: "text", lines: [pick(["alias al = Assets:B", "alias al = Assets:C", "alias Assets:B = Assets:Moved", "end aliases"])] }];
        case 5:
          shapes.add("apply account");
          own.applied++;
          return [{ kind: "apply", name: pick(["top", "Assets", "box"]) }];
        case 6:
          if (own.applied === 0) return [{ kind: "text", lines: ["; a comment"] }];
          own.applied--;
          shapes.add("end apply account");
          return [{ kind: "apply", name: null }];
        default:
          shapes.add("P");
          return [{ kind: "text", lines: [`P 2026-01-0${1 + int(5)} ${pick(["XX", "USD"])} ${pick(["2", "1.5", "3.25"])} EUR`] }];
      }
    };

    const include = (from: GenFile, written: string, targets: GenFile[]): Item => {
      if (written.startsWith("..")) shapes.add("..");
      else if (chance(0.15)) {
        written = `./${written}`;
        shapes.add("./");
      }
      const keyword = chance(0.15) ? "!include" : "include";
      if (keyword === "!include") shapes.add("!include");
      if (targets.includes(from)) throw new Error("a file is not a target of its own directive");
      return { kind: "include", keyword, written, targets };
    };

    /** A directory of files that only a wildcard names. */
    const group = (from: GenFile, depth: number): Item => {
      const form = pick(["*", "*", "?", "[ab]", "[!z]*", "**/*", "**"] as const);
      const at = posix.join(pick(DIRS), `g${++serial}`);
      // Now and then the file that globs a directory is in it: its own pattern matches it, and it is skipped.
      const index = chance(0.2) ? newFile(posix.join(at, form === "?" || form === "[ab]" ? "a.journal" : "index.journal"), { shareable: false }) : null;
      const names =
        form === "?" ? ["a", "b", "z", "9", "B"] : form === "[ab]" ? ["a", "b"] : form === "[!z]*" ? GROUP_NAMES.filter((n) => !n.startsWith("z")) : [...GROUP_NAMES];
      const chosen = [...names].sort(() => r() - 0.5).slice(0, 1 + int(Math.min(3, names.length)));
      const members: GenFile[] = [];
      for (const [i, base] of chosen.entries()) {
        const sub = form.startsWith("**") && i > 0 && chance(0.6) ? "in/" : "";
        const name = posix.join(at, `${sub}${base}.journal`);
        if (!exists(name)) members.push(newFile(name));
      }
      // Later members first, so that an earlier one may name a later one: the wildcard then finds it read.
      for (const member of [...members].reverse()) {
        fill(member, depth + 1, false);
        finished.push(member);
      }
      const [first, later] = [members[0], members[members.length - 1]];
      if (first && later && first !== later && chance(0.2)) {
        first.items.push(include(first, relative(first.name, later.name), [later]));
        shapes.add("a match read before its turn");
      }
      const pattern = `${form}.journal`;
      shapes.add(`wildcard ${form}`);
      shapes.add("wildcard");
      // What the pattern reads from anywhere else: the file that globs its own directory is one of them.
      groups.push({ dir: at, pattern, members: index ? [...members, index] : members });
      if (!index) return include(from, relative(from.name, posix.join(at, pattern)), members);
      shapes.add("wildcard matching its own file");
      const own = { year: false, applied: 0 };
      index.items.push(transaction(own), include(index, pattern, members), transaction(own));
      finished.push(index);
      return include(from, relative(from.name, index.name), [index]);
    };

    const child = (from: GenFile, depth: number, own: { year: boolean; applied: number }): Item | null => {
      const roll = r();
      const shareable = finished.filter((f) => f.shareable && f !== from);
      if (roll < 0.22 && shareable.length > 0) {
        const target = pick(shareable);
        return include(from, relative(from.name, target.name), [target]);
      }
      if (roll < 0.28) {
        const again = groups.filter((g) => !g.members.includes(from) && g.members.every((m) => finished.includes(m) && m.shareable));
        if (again.length > 0) {
          const g = pick(again);
          shapes.add("wildcard again");
          return include(from, relative(from.name, posix.join(g.dir, g.pattern)), g.members);
        }
      }
      if (depth >= 3) return null;
      if (roll < 0.5) return group(from, depth);
      let dir = chance(0.5) ? dirOf(from.name) : pick(DIRS);
      // Nothing else goes into a directory a wildcard reads.
      if (/(^|\/)g\d+(\/|$)/.test(dir)) dir = "other";
      const file = newFile(freshName(dir), { shareable: !own.year });
      // A child of a file with a year may leave the year out of its dates.
      fill(file, depth + 1, own.year);
      finished.push(file);
      return include(from, relative(from.name, file.name), [file]);
    };

    const fill = (file: GenFile, depth: number, inheritsYear: boolean): void => {
      // A file that uses its parent's year starts with a dated transaction relying on it.
      const own = { year: inheritsYear && chance(0.5), applied: 0 };
      if (own.year) {
        file.shareable = false;
        shapes.add("a child that relies on its parent's year");
      }
      for (let k = 0, n = 2 + int(depth === 0 ? 6 : 4); k < n; k++) {
        const roll = r();
        if (roll < 0.3) file.items.push(transaction(own));
        else if (roll < 0.45) file.items.push(jar(own));
        else if (roll < 0.65) file.items.push(...directive(own));
        else {
          const item = child(file, depth, own);
          if (item) file.items.push(item);
        }
      }
      // Transactions after the last include, on the same days.
      file.items.push(transaction(own));
      if (chance(0.3)) file.items.push(jar(own));
    };

    const roots: GenFile[] = [];
    for (let k = 0, n = chance(0.35) ? 2 + int(2) : 1; k < n; k++) {
      const root = newFile(freshName(k === 0 ? "" : pick(["", "other", "second"])), { shareable: false });
      fill(root, 0, false);
      // Every tree includes something.
      if (!root.items.some((i) => i.kind === "include")) {
        const file = newFile(freshName(pick(DIRS)));
        fill(file, 1, false);
        finished.push(file);
        root.items.splice(int(root.items.length), 0, include(root, relative(root.name, file.name), [file]));
      }
      roots.push(root);
    }

    // The manifest in a random order; the starts are the files no directive names, in that order.
    const manifest = [...files].sort(() => r() - 0.5);
    const named = new Set(files.flatMap((f) => f.items.flatMap((i) => (i.kind === "include" ? i.targets : []))));
    const starts = manifest.filter((f) => !named.has(f));

    // Conversion accounts: a swap that balances only if a declaration anywhere in its tree covers `equity:x`. Neither goes into
    // a file read inside an `apply account` block, which would give the account another name.
    const inBlock = filesInBlocks(starts);
    for (const start of starts) {
      if (!chance(0.3)) continue;
      const reached = [...reach(start)].filter((f) => !inBlock.has(f));
      if (reached.length === 0) continue;
      const declaring = pick(reached);
      const swapping = pick(reached);
      declaring.items.splice(int(declaring.items.length + 1), 0, { kind: "declaration", lines: ["account equity:x  ; type: V"] });
      // Before any directive of the file, which could change how its numbers are read.
      swapping.items.unshift({
        kind: "text",
        lines: ["2026-01-02 swap", "    equity:x  -11 USD", "    equity:x  10 EUR", "    assets:dollars  11 USD @@ 10 EUR", "    assets:euros  -10 EUR"],
      });
      shapes.add("conversion account");
      if (declaring !== swapping) shapes.add("conversion account declared in another file");
    }

    // One thing wrong, in a file that is read.
    let broken: { item: Item; helper: GenFile | null } | null = null;
    let selfOf: { file: GenFile; item: Item } | null = null;
    if (invalid) {
      const all = [...new Set(starts.flatMap((s) => [...reach(s)]))];
      const children = all.filter((f) => !starts.includes(f));
      const put = (file: GenFile, item: Item, helper: GenFile | null = null) => {
        file.items.splice(int(file.items.length + 1), 0, item);
        broken = { item, helper };
      };
      const bad = (file: GenFile, written: string) => put(file, { kind: "include", keyword: "include", written, targets: [] });
      if (invalid === "missing target") bad(pick(all), "absent.journal");
      else if (invalid === "empty wildcard") bad(pick(all), pick(["nothing/*.journal", "none-*.journal", "**/nothing-?.journal"]));
      else if (invalid === "escape") {
        const file = pick(all);
        bad(file, `${"../".repeat(file.name.split("/").length)}nowhere.journal`);
      } else if (invalid === "cycle") {
        const from = pick(children);
        // Back to a file that is open while `from` is first read, but not to a start, which would be one no longer (that
        // cycle without a start is a corpus case). With nothing between, `from` and a new file name each other.
        let to = pick(chainTo(starts, from).slice(1, -1));
        let helper: GenFile | null = null;
        if (!to) {
          // Wildcard targets are already fixed, so the helper must stay outside their directories.
          to = helper = newFile(`loop${++serial}.journal`);
          manifest.splice(int(manifest.length + 1), 0, to);
          to.items.push({ kind: "include", keyword: "include", written: relative(to.name, from.name), targets: [from] });
        }
        put(from, { kind: "include", keyword: "include", written: relative(from.name, to.name), targets: [to] }, helper);
      } else if (invalid === "self include") {
        // One of several starts would be no start any longer, and read after them: another order, not this difference.
        const file = pick(starts.length > 1 ? children : all);
        const item: Item = { kind: "include", keyword: "include", written: relative(file.name, file.name), targets: [] };
        put(file, item);
        selfOf = { file, item };
      } else if (invalid === "parse error in a child") {
        put(pick(children), { kind: "text", lines: ["2026-13-01 impossible", "    Assets:A  1 EUR", "    Equity:O"] });
      } else put(pick(children), { kind: "jar", date: "", written: "2026-01-03", form: "assert", units: 1, wrong: true });
    }

    // The walk: what is fresh at each directive, the order of the jar postings, and the account each is on.
    const read = new Set<GenFile>();
    const open = new Set<GenFile>();
    const startOf: Record<string, string> = {};
    const controls: TreeFile[] = [];
    const replaced = new Map<Item, string>();
    let balances: { jar: Jar; account: string; order: number }[] = [];
    let order = 0;
    // Every time the subtree reads a file, not only the first: after X, Y, X it is X's mark that holds. Each declaration
    // goes inside the `apply account` blocks of the subtree that are open at it, which name a conversion account.
    const declarations = (file: GenFile, above = new Set<GenFile>(), outer: string[] = []): string[] => {
      if (above.has(file)) return [];
      above.add(file);
      const blocks = [...outer];
      const lines = file.items.flatMap((i) => {
        if (i.kind === "apply") {
          if (i.name === null) blocks.pop();
          else blocks.push(i.name);
        }
        if (i.kind === "declaration") return [...blocks.map((b) => `apply account ${b}`), ...i.lines, ...blocks.map(() => "end apply account")];
        if (i.kind !== "include") return [];
        return [...i.targets].sort((a, b) => byCodePoint(a.name, b.name)).flatMap((t) => declarations(t, above, blocks));
      });
      above.delete(file);
      return lines;
    };
    const extra = (from: GenFile, lines: string[]): string => {
      const name = posix.join(dirOf(from.name), `.control${++serial}.journal`);
      controls.push({ name, text: `${lines.join("\n")}\n` });
      return posix.basename(name);
    };
    const walk = (file: GenFile, start: GenFile, prefix: string[]): void => {
      read.add(file);
      open.add(file);
      startOf[file.name] = start.name;
      const applied = [...prefix];
      for (const item of file.items) {
        if (item.kind === "apply") {
          if (item.name === null) applied.pop();
          else applied.push(item.name);
        } else if (item.kind === "jar") balances.push({ jar: item, account: [...applied, "assets:jar"].join(":"), order: order++ });
        else if (item.kind === "include") {
          const targets = [...item.targets].sort((a, b) => byCodePoint(a.name, b.name));
          if (targets.length > 1 && targets.some((t, i) => t !== item.targets[i])) shapes.add("wildcard matches out of the order made");
          // A directive that closes a cycle stays as it is: the reference must see it too.
          const cycle = targets.some((t) => open.has(t));
          let repeats = 0;
          const now: string[] = [];
          for (const target of targets) {
            if (open.has(target)) continue;
            if (read.has(target)) {
              repeats++;
              shapes.add(startOf[target.name] === start.name ? "shared file" : "file shared by two starts");
              const declared = declarations(target);
              if (declared.length > 0) {
                shapes.add("repeated file with declarations");
                // As resolved at the first reading: outside every `apply account` block the directive is in.
                now.push(`include ${extra(file, [...applied.map(() => "end apply account"), ...declared])}`);
              }
            } else {
              now.push(`include ${relative(file.name, target.name)}`);
              walk(target, start, applied);
            }
          }
          if (repeats > 0 && !cycle) {
            if (repeats === targets.length && now.length === 0) replaced.set(item, "");
            else if (now.length === 1 && targets.length === 1) replaced.set(item, now[0] as string);
            else {
              shapes.add("wildcard partly repeated");
              replaced.set(item, `include ${extra(file, now)}`);
            }
          }
        }
      }
      open.delete(file);
    };
    for (const start of starts) {
      const from = balances.length;
      walk(start, start, []);
      // Each start has its own running balances: by date, ties in the order read.
      const own = balances.slice(from);
      const totals = new Map<string, number>();
      for (const { jar, account } of own.map((b) => ({ ...b, on: dated(b.jar) })).sort((a, b) => (a.on < b.on ? -1 : a.on > b.on ? 1 : a.order - b.order))) {
        const before = totals.get(account) ?? 0;
        const after = jar.form === "assign" ? jar.units : before + jar.units;
        totals.set(account, after);
        const tail = jar.form === "plain" ? `${jar.units} EUR` : jar.form === "assign" ? `= ${jar.units} EUR` : `${jar.units} EUR = ${after + (jar.wrong ? 1 : 0)} EUR`;
        jar.text = `${jar.written} jar\n    assets:jar  ${tail}\n    Equity:O`;
      }
      if (new Set(own.map((b) => fileOf(files, b.jar))).size > 1) shapes.add("balances across files");
    }
    balances = [];

    const render = (file: GenFile, control: boolean, without?: Item): TreeFile & { selfLine: number } => {
      const lines: string[] = [];
      let selfLine = 0;
      for (const item of file.items) {
        if (selfOf?.item === item) selfLine = lines.length + 1;
        if (item === without) lines.push(...(item.kind === "text" ? item.lines.map(() => "") : [""]));
        else if (item.kind === "include") lines.push((control ? replaced.get(item) : undefined) ?? `${item.keyword} ${item.written}`);
        else if (item.kind === "apply") lines.push(item.name === null ? "end apply account" : `apply account ${item.name}`);
        else if (item.kind === "jar") lines.push(...(item.text ?? "; unread").split("\n"));
        else lines.push(...item.lines);
      }
      return { name: file.name, text: `${lines.join("\n")}\n`, selfLine };
    };
    const depthOf = (file: GenFile): number =>
      Math.max(0, ...file.items.flatMap((i) => (i.kind === "include" && invalid !== "cycle" ? i.targets.map((t) => 1 + depthOf(t)) : [])));
    if (invalid !== "cycle") shapes.add(`depth ${Math.max(...starts.map(depthOf))}`);
    if (starts.length > 1) shapes.add("several starts");
    if (files.some((f) => files.some((o) => o !== f && posix.basename(o.name) === posix.basename(f.name)))) shapes.add("one basename in two directories");
    if (files.some((f) => f.name.includes("/"))) shapes.add("subdirectories");

    const set = manifest.map((f) => render(f, false));
    const self = selfOf ? set.find((f) => f.name === selfOf.file.name) : undefined;
    // hledger `-I` reads past a failed assertion and skips a self include.
    const stops = broken !== null && invalid !== "failed assertion in a child" && invalid !== "self include" ? (broken as { item: Item; helper: GenFile | null }) : null;
    return {
      repaired: stops && manifest.filter((f) => f !== stops.helper).map((f) => render(f, false, stops.item)).map(({ name, text }) => ({ name, text })),
      manifest: set.map(({ name, text }) => ({ name, text })),
      reference: [...manifest.map((f) => render(f, true)).map(({ name, text }) => ({ name, text })), ...controls],
      starts: starts.map((f) => f.name),
      startOf,
      invalid,
      selfAt: self ? `${self.name}:${self.selfLine} include-cycle` : null,
      shapes: [...shapes],
    };
  };
}

const dated = (jar: Jar): string => (jar.written.includes("/") ? `2026-${jar.written.replace("/", "-")}` : jar.written);
const fileOf = (files: GenFile[], jar: Jar): GenFile | undefined => files.find((f) => f.items.includes(jar));

/** The files a start first reads while an `apply account` block is open. */
function filesInBlocks(starts: GenFile[]): Set<GenFile> {
  const read = new Set<GenFile>();
  const inside = new Set<GenFile>();
  const walk = (file: GenFile, outer: number) => {
    read.add(file);
    if (outer > 0) inside.add(file);
    let applied = outer;
    for (const item of file.items) {
      if (item.kind === "apply") applied += item.name === null ? -1 : 1;
      else if (item.kind === "include") for (const target of [...item.targets].sort((a, b) => byCodePoint(a.name, b.name))) if (!read.has(target)) walk(target, applied);
    }
  };
  for (const start of starts) {
    // Each start's own first reading: a later start reads a shared file again, and inside a block hledger then declares a
    // conversion account under the block's name, where ledgermill keeps the first one. Such a tree is not written.
    read.clear();
    walk(start, 0);
  }
  return inside;
}

/** `file` and every file it includes, directly or not. */
function reach(file: GenFile, seen = new Set<GenFile>()): Set<GenFile> {
  if (seen.has(file)) return seen;
  seen.add(file);
  for (const item of file.items) if (item.kind === "include") for (const target of item.targets) reach(target, seen);
  return seen;
}

/** The files open, in order, when `target` is first read: from its start down to itself. */
function chainTo(starts: GenFile[], target: GenFile): GenFile[] {
  const seen = new Set<GenFile>();
  const find = (file: GenFile): GenFile[] | null => {
    if (file === target) return [file];
    seen.add(file);
    for (const item of file.items)
      if (item.kind === "include")
        for (const next of [...item.targets].sort((a, b) => byCodePoint(a.name, b.name))) {
          const rest = seen.has(next) ? null : find(next);
          if (rest) return [file, ...rest];
        }
    return null;
  };
  for (const start of starts) {
    const chain = find(start);
    if (chain) return chain;
  }
  throw new Error(`${target.name} is not read`);
}

// ───────────── the run ─────────────
export type TreeRun = {
  count: number;
  seed: number;
  saveDir: string | null;
  keep: boolean;
  saveSkipped: boolean;
  /** The Beancount files of one mixed set, made by fuzz.ts's generator. */
  beancount: (count: number) => string[];
  /** The `--value` and holdings questions of one set. */
  questions: () => { queries: Query[]; holdings: HoldingQuestion[] };
};

/** Whether line `line` (from 1) of `file` is one that holds a number sample. */
const holdsSample = (files: TreeFile[], file: string, line: number): boolean =>
  /^(D|commodity|\s+format)\s/.test(files.find((f) => f.name === file)?.text.split("\n")[line - 1] ?? "");

/**
 * When hledger's first error on the tree as it is stands on a `commodity`, `format` or `D` line: whether ours is there too.
 * Null otherwise: hledger counts a repeated file's transactions twice, so no other error of that tree is comparable. For the
 * same reason it is asked with `-I`: an assertion that counting twice breaks would hide a later start's refusal.
 */
export async function refusedSample(files: CaseFiles): Promise<{ at: Position; verdict: Verdict } | null> {
  const made = treeCase(files);
  try {
    const journals = made.paths.filter((p) => p.endsWith(".journal"));
    const ref = await runHledger(Object.assign(journals, { layout: made.paths.layout }), ["-I"]);
    if (ref.ok || !ref.first) return null;
    const { file, line } = ref.first;
    if (!holdsSample(files.manifest, file, line)) return null;
    const at = ref.first;
    const ours = runOurs(made.paths);
    if ("thrown" in ours) return { at, verdict: { status: "FAIL", note: `wasm threw: ${ours.thrown}` } };
    // A refused sample is a `parse-error`. Ours may also hold an assertion of an earlier start, or the literal self include
    // that hledger skips.
    const errors = ours.findings.filter((f) => f.code === "parse-error" && f.file.endsWith(".journal"));
    return { at, verdict: compareRejection(ref, errors, layoutOf(made.paths).name) };
  } finally {
    made.dispose();
  }
}

/**
 * For a tree hledger stops reading at what is wrong, which may have samples we refuse further on: the control tree cannot
 * refuse those, so they would fail its comparison. Null when we refuse none. Otherwise the tree is judged here, and passes
 * only if its first error is hledger's on the control tree (on the tree as it is, an assertion that counting twice breaks
 * could come first) and hledger refuses every sample we refuse. That second part is asked of `repaired`, one refusal at a
 * time, leaving each refused line empty to reach the next. So nothing is excused that hledger did not refuse itself: a
 * sample only we refuse stays unconfirmed, and fails.
 *
 * `tree` is the generated one, without Beancount files: next to those, findings are listed by the place of their file in
 * the set, not in the order read.
 */
async function samplesBehind(tree: GeneratedTree, repaired: TreeFile[]): Promise<Verdict | null> {
  const made = treeCase(tree);
  try {
    const ours = runOurs(made.paths);
    // The comparison with the control tree reports a crash.
    if ("thrown" in ours) return null;
    const errors = ours.findings.filter((f) => f.severity === "error");
    const unconfirmed = new Set(errors.filter((f) => f.code === "parse-error" && holdsSample(tree.manifest, f.file, f.line)).map((f) => `${f.file}:${f.line}`));
    if (unconfirmed.size === 0) return null;
    for (let rest = repaired; unconfirmed.size > 0; ) {
      const next = await refusedSample({ manifest: rest, starts: tree.starts, startOf: tree.startOf });
      if (next?.verdict.status !== "PASS") {
        return { status: "FAIL", note: `ours refuses the sample at ${[...unconfirmed].join(", ")}, not confirmed by hledger${next ? `: ${next.verdict.note}` : ""}` };
      }
      const { file, line } = next.at;
      unconfirmed.delete(`${file}:${line}`);
      rest = rest.map((f) => (f.name === file ? { name: f.name, text: blankLines(f.text, [line]) } : f));
    }
    // The starts of the control tree.
    const ref = await runHledger(made.paths);
    if (ref.ok) return { status: "FAIL", note: "hledger accepts a tree with something wrong in it" };
    return compareRejection(ref, errors, layoutOf(made.paths).name);
  } finally {
    made.dispose();
  }
}

/** Compare `count` random include trees, print what they exercised, and set the exit code on a failure. */
export async function fuzzTrees({ count, seed, saveDir, keep, saveSkipped, beancount, questions }: TreeRun): Promise<void> {
  const generate = treeGenerator(seed);
  const own = rng(seed ^ 0x1b873593);
  const raw = newCounts();
  const t = tallies();
  const self = newCounts();
  const shapes = new Map<string, number>();
  const note = (shape: string) => shapes.set(shape, (shapes.get(shape) ?? 0) + 1);
  const invalid = new Map<Invalid, { made: number; rejected: number }>();
  let [valid, accepted] = [0, 0];
  const samples = newCounts();
  for (let k = 0; k < count; k++) {
    const tree = generate();
    for (const shape of tree.shapes) note(shape);
    let { manifest, reference, starts } = tree;
    if (own() < 0.4) {
      note("mixed with Beancount files");
      const bean = beancount(own() < 0.7 ? 1 : 2).map((text, i) => ({ name: `${own() < 0.3 ? "bean/" : ""}tree${k}-${i}.beancount`, text }));
      for (const file of bean) {
        const at = Math.floor(own() * (manifest.length + 1));
        manifest = [...manifest.slice(0, at), file, ...manifest.slice(at)];
      }
      reference = [...reference, ...bean];
      starts = manifest.map((f) => f.name).filter((name) => starts.includes(name) || bean.some((b) => b.name === name));
    }
    const made = treeCase({ manifest, reference, starts, startOf: tree.startOf });
    let refused = (await refusedSample({ manifest, starts, startOf: tree.startOf }))?.verdict ?? null;
    if (!refused && tree.repaired) refused = await samplesBehind(tree, tree.repaired);
    const { queries, holdings } = questions();
    let verdict: Verdict;
    try {
      const hledger = Object.assign(
        made.paths.filter((p) => p.endsWith(".journal")),
        { layout: made.paths.layout },
      );
      const ref = await runHledger(hledger);
      if (tree.invalid === null) {
        valid++;
        if (ref.ok) accepted++;
      } else {
        const tried = invalid.get(tree.invalid) ?? { made: 0, rejected: 0 };
        // hledger reads past a literal self include: there the set is the one rejected.
        invalid.set(tree.invalid, { made: tried.made + 1, rejected: tried.rejected + (ref.ok && tree.invalid !== "self include" ? 0 : 1) });
      }
      if (refused) {
        // The control tree names a file once, so it cannot refuse a sample on a second reading: the raw tree is the
        // reference, and a refused tree has nothing else to compare.
        verdict = refused;
        countVerdict(samples, verdict);
      } else if (tree.selfAt) {
        // The approved difference: hledger on the control tree accepts (or fails for itself), the set reports the cycle.
        const ours = runOurs(made.paths);
        const errors = "thrown" in ours ? [ours.thrown] : ours.findings.filter((f) => f.severity === "error" && f.file.endsWith(".journal")).map((f) => `${f.file}:${f.line} ${f.code}`);
        // A tree may hold an error of its own besides (a number only one reading of which is a sample, say): then hledger's
        // first error or the cycle comes first, and the cycle is reported all the same.
        const first = ref.ok || !ref.first ? null : `${ref.first.file}:${ref.first.line} `;
        const holds = ref.ok
          ? JSON.stringify(errors) === JSON.stringify([tree.selfAt])
          : errors.includes(tree.selfAt) && (errors[0] === tree.selfAt || (first !== null && (errors[0] ?? "").startsWith(first)));
        verdict = holds
          ? { status: "PASS", note: "" }
          : { status: "FAIL", note: `self include: hledger ${ref.ok ? "accepts" : `rejects (${ref.message} ${first})`}, ours ${errors.join(", ") || "no error"}, expected ${tree.selfAt}` };
        countVerdict(self, verdict);
      } else {
        const compared = await compareAll(made.paths, false, queries, { holdings });
        countVerdict(raw, compared.raw);
        tally(compared, t);
        verdict = summarize(compared);
      }
    } finally {
      if (keep) console.log(`tree ${k} kept in ${made.root}`);
    }
    const unexpected = verdict.status === "SKIP" && !EXPECTED_SKIPS.has(skipReason(verdict.note));
    if (verdict.status === "FAIL" || unexpected) {
      const shown = (files: TreeFile[]) => files.map((f) => `--- ${f.name}\n${f.text}`).join("");
      console.log(`${unexpected ? "UNEXPECTED SKIP" : "FAIL"} tree#${k} ${verdict.note}\nstarts: ${starts.join(" ")}\n${shown(manifest)}`);
      process.exitCode = 1;
    }
    if (saveDir && (verdict.status === "FAIL" || (verdict.status === "SKIP" && (unexpected || saveSkipped)))) {
      const at = join(saveDir, `tree-${seed}-${k}`);
      mkdirSync(at, { recursive: true });
      saveCase(at, { manifest, reference, starts, startOf: tree.startOf }, verdict.note);
    }
    if (!keep) made.dispose();
  }
  const m = t.multi;
  console.log(`fuzz --multi include trees (seed ${seed}): ${count} trees, raw ${countsLine(raw)}; self includes ${countsLine(self)}; refused at a number sample ${countsLine(samples)}`);
  console.log(`  valid trees: ${valid}, hledger accepts ${accepted} (${valid ? Math.round((100 * accepted) / valid) : 0}%)`);
  console.log(`  invalid trees (made, of which rejected): ${INVALID.map((i) => `${i} ${invalid.get(i)?.made ?? 0}/${invalid.get(i)?.rejected ?? 0}`).join(", ")}`);
  console.log(`  trees with each shape: ${[...shapes].sort(([a], [b]) => a.localeCompare(b)).map(([s, n]) => `${s} ${n}`).join(", ")}`);
  console.log(`  hledger trees alone: postings ${countsLine(t.postings)}; prices ${countsLine(t.prices)}; format ${formatLine(t)}; --cost ${countsLine(t.cost)}; --value ${countsLine(t.value)}; holdings ${countsLine(t.holdings)}`);
  console.log(`  mixed sets: postings ${countsLine(m.postings)}; prices ${countsLine(m.prices)}; --cost ${countsLine(m.cost)}; --value ${countsLine(m.value)}; holdings ${countsLine(m.holdings)}`);
  const unexpected = unexpectedSkips(raw, self, samples, t.format, t.cost, t.value, t.postings, t.prices, t.holdings, m.postings, m.prices, m.cost, m.value, m.holdings);
  for (const [k, n] of Object.entries(unexpected)) console.log(`UNEXPECTED SKIP ${k} (${n}): a refusal not in EXPECTED_SKIPS (lib.ts)`);
  const failed = [raw, self, samples, t.format, t.cost, t.value, t.postings, t.prices, t.holdings, m.postings, m.prices, m.cost, m.value, m.holdings].some((c) => c.FAIL > 0);
  if (failed || Object.keys(unexpected).length > 0) process.exitCode = 1;
}
