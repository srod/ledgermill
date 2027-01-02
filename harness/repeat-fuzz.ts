// The repeated includes of `fuzz.ts --multi`: children named again, directly, by a file that is itself named twice and by
// sibling files, with `commodity`, `format` and `D` samples that hledger can refuse on a second reading, some with no
// symbol, which take what `D` is then in force (spec/hledger/includes.md). A child may end with no newline or with a
// carriage return. The reference is the raw tree, since the control tree of includes-fuzz.ts names a file once and
// so cannot refuse it again. No child holds a transaction, so an accepted tree reads the same either way. Its own random stream.
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { saveCase, type TreeFile, treeCase } from "./include-tree.ts";
import { compareRejection, count as countVerdict, counts as newCounts, countsLine, diffTransactions, EXPECTED_SKIPS, runHledger, runOurs, skipReason, type Verdict } from "./lib.ts";
import { rng } from "./rng.ts";

const SYMBOLS = ["EUR", "USD", '""'] as const;
const SAMPLES = ["1000.00", "1000,00", "1.000,00", "1,000.00", "1.000", "1,000", "1000.", "1000,", "1 000,00", "1 000.0", "1000.000", "1,00"] as const;
const CHILDREN = ["c.journal", "d.journal", "e.journal"] as const;

export function repeatTrees(seed: number): () => { files: TreeFile[]; starts: string[] } {
  const r = rng(seed ^ 0x4cf5ad43);
  const int = (n: number) => Math.floor(r() * n);
  const pick = <T>(xs: readonly T[]): T => xs[int(xs.length)] as T;

  const sample = (symbol: string = pick(SYMBOLS)) => (int(5) === 0 ? pick(SAMPLES) : `${pick(SAMPLES)} ${symbol}`);
  const declaration = (): string => {
    switch (int(10)) {
      case 0:
        return `decimal-mark ${pick([".", ","])}`;
      case 1:
      case 2:
        return `D ${sample()}`;
      case 3:
        return `commodity ${pick(SYMBOLS)}`;
      case 4: {
        const symbol = pick(SYMBOLS);
        return [`commodity ${symbol}`, ...Array.from({ length: 1 + int(3) }, () => `  format ${sample(symbol)}`)].join("\n");
      }
      default:
        return `commodity ${sample()}`;
    }
  };
  const transaction = () => `2026-01-0${1 + int(9)} t\n    a  ${pick(["1,000", "1.000", "1,5", "1.5"])}${pick([" EUR", " USD", ""])}\n    b`;
  /** A file that names those of `below`; only a start holds transactions, and ends with one. */
  const file = (below: readonly string[], start: boolean): string => {
    const lines = Array.from({ length: 1 + int(start ? 8 : 4) }, () => {
      const roll = int(10);
      if (below.length > 0 && roll < (start ? 5 : 3)) return `include ${pick(below)}`;
      return start && roll === 9 ? transaction() : declaration();
    });
    return start ? `${[...lines, transaction()].join("\n")}\n` : `${lines.join("\n")}${pick(["\n", "\n", "\n", "", "\r"])}`;
  };

  return () => {
    const children = CHILDREN.slice(0, 1 + int(CHILDREN.length));
    const starts = int(5) === 0 ? ["m.journal", "n.journal"] : ["m.journal"];
    const files = [...starts.map((name) => ({ name, text: file(children, true) })), ...children.map((name, i) => ({ name, text: file(children.slice(i + 1), false) }))];
    // A child nothing includes would be a start of its own for us only.
    const main = files[0] as TreeFile;
    for (const child of children) if (!files.some((f) => f.text.includes(`include ${child}\n`))) main.text = `include ${child}\n${main.text}`;
    return { files, starts };
  };
}

async function compare(paths: string[]): Promise<{ verdict: Verdict; refusedAt: string | null }> {
  const ref = await runHledger(paths);
  const ours = runOurs(paths);
  if ("thrown" in ours) return { verdict: { status: "FAIL", note: `wasm threw: ${ours.thrown}` }, refusedAt: null };
  const errors = ours.findings.filter((f) => f.severity === "error");
  if (!ref.ok) return { verdict: compareRejection(ref, errors), refusedAt: ref.first?.file ?? "" };
  const diff = errors[0] ? `ours reports ${errors[0].code} at ${errors[0].file}:${errors[0].line}, hledger accepts` : diffTransactions(ref.transactions, ours.transactions, false);
  return { verdict: diff ? { status: "FAIL", note: diff } : { status: "PASS", note: "" }, refusedAt: null };
}

/** Compare `count` trees of repeated includes, and set the exit code on a failure. */
export async function fuzzRepeats(count: number, seed: number, saveDir: string | null): Promise<void> {
  const generate = repeatTrees(seed);
  const results = newCounts();
  let [accepted, inChild] = [0, 0];
  for (let k = 0; k < count; k++) {
    const { files, starts } = generate();
    const made = treeCase({ manifest: files, starts });
    try {
      const { verdict, refusedAt } = await compare(made.paths);
      countVerdict(results, verdict);
      if (refusedAt === null) accepted++;
      else if (!starts.includes(refusedAt)) inChild++;
      if (verdict.status === "FAIL" || (verdict.status === "SKIP" && !EXPECTED_SKIPS.has(skipReason(verdict.note)))) {
        console.log(`FAIL repeat#${k} ${verdict.note}\nstarts: ${starts.join(" ")}\n${files.map((f) => `--- ${f.name}\n${f.text}`).join("")}`);
        process.exitCode = 1;
        if (saveDir) {
          const at = join(saveDir, `repeat-${seed}-${k}`);
          mkdirSync(at, { recursive: true });
          saveCase(at, { manifest: files, starts }, verdict.note);
        }
      }
    } finally {
      made.dispose();
    }
  }
  console.log(`fuzz --multi repeated includes (seed ${seed}): ${count} trees, ${countsLine(results)}; hledger accepts ${accepted}, refuses ${count - accepted} (${inChild} at a place in a child)`);
}
