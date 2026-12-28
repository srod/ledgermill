import { join } from "node:path";
import { beanCaseFiles, compareBeanTree, type BeanTree } from "./bean-includes.ts";
import { saveCase } from "./include-tree.ts";
import { count as tally, counts, countsLine } from "./lib.ts";
import { rng } from "./rng.ts";

const shapes = ["nested", "wildcard", "recursive"] as const;
type BeanTreeShape = (typeof shapes)[number];
const include = (target: string) => `include "${target}"\n`;

/** Each index can be replayed independently and does not consume any flat-fuzzer draws. */
export function generatedBeanTree(seed: number, index: number): BeanTree & { shape: BeanTreeShape } {
  const random = rng(seed ^ Math.imul(index + 1, 0x9e3779b9));
  const int = (n: number) => Math.floor(random() * n);
  const shape = shapes[index % shapes.length] ?? "nested";
  const day = 2 + int(24);
  const date = `2038-04-${String(day).padStart(2, "0")}`;
  const through = `2038-04-${String(day + 1).padStart(2, "0")}`;
  const main = "main.bean";
  const branch = "branch/entry.bean";
  const paths = shape === "nested" ? ["branch/deep/part.bean", "sibling/part.bean"]
    : shape === "wildcard" ? ["parts/a.bean", "parts/z.bean"]
    : ["parts/a.bean", "parts/north/deep/a.bean", "parts/south/a.bean"];
  let units = 0;
  const leaves = paths.map((name, i) => {
    const n = 1 + int(4);
    units += n;
    // Distinct prices at the same date and line make valuation depend on discovery, not just row count.
    const price = (i + 1) * 10 + int(9);
    const cost = `${2 + int(6)}.${int(10)}`;
    return { name, text: `${date} price ITEM  ${price} EUR\n${date} * "Purchase ${i}"\n  Assets:Stock  ${n} ITEM {${cost} EUR}\n  Assets:Cash\n` };
  });
  const body = `2038-04-01 open Assets:Stock ITEM\n2038-04-01 open Assets:Cash EUR\n${through} balance Assets:Stock  ${units} ITEM\n`;
  const glob = shape === "recursive" ? "parts/**/*.bean" : int(2) ? "parts/[az].bean" : "parts/?.bean";
  const mainFile = { name: main, text: body + (shape === "nested" ? include(branch) + include("sibling/part.bean") : include(glob)) };
  const files = [mainFile, ...leaves];
  if (shape === "nested") files.push({ name: branch, text: include(int(2) ? "./deep/part.bean" : "deep/part.bean") });
  for (let i = files.length - 1; i > 0; i--) {
    const j = int(i + 1);
    [files[i], files[j]] = [files[j]!, files[i]!];
  }
  const position = (name: string) => `${name}:2 Purchase ${paths.indexOf(name)}`;
  const name = `bean-tree-${seed}-${index}`;
  if (shape === "nested") return { name, shape, main, files, date: through, raw: { walk: paths.toReversed().map(position) } };
  const matches = files.filter((f) => f !== mainFile).map((f) => f.name);
  return {
    name, shape, main, files, date: through,
    raw: { walk: paths.map(position), unordered: true },
    control: { edits: { [main]: body + matches.map(include).join("") }, walk: matches.map(position) },
  };
}

function saveBeanTree(dir: string, tree: BeanTree, note: string): void {
  saveCase(dir, beanCaseFiles(tree), note);
  if (tree.control) saveCase(join(dir, "control"), beanCaseFiles(tree, true), note);
}

export async function compareGeneratedBeanTree(seed: number, index: number, keepDir?: string, saveDir?: string) {
  const tree = generatedBeanTree(seed, index);
  const verdict = await compareBeanTree(tree);
  if (keepDir) saveBeanTree(join(keepDir, tree.name), tree, verdict.note);
  if (verdict.status === "FAIL") {
    console.log(`FAIL ${tree.name} (${tree.shape}) ${verdict.note}\n${JSON.stringify(tree, null, 2)}`);
    if (saveDir) saveBeanTree(join(saveDir, tree.name), tree, verdict.note);
  }
  return { shape: tree.shape, verdict };
}

export async function fuzzBeanTrees(count: number, seed: number, keepDir?: string, saveDir?: string): Promise<void> {
  const results = { nested: counts(), wildcard: counts(), recursive: counts() };
  for (let k = 0; k < count; k++) {
    const { shape, verdict } = await compareGeneratedBeanTree(seed, k, keepDir, saveDir);
    tally(results[shape], verdict);
  }
  for (const [shape, result] of Object.entries(results)) console.log(`  Beancount include trees (${shape}): ${countsLine(result)}`);
  if (Object.values(results).some((c) => c.FAIL + c.SKIP > 0)) process.exitCode = 1;
}
