// bun harness/real.ts [--quiet] JOURNAL...
// Same comparison for journals given on the command line (private journals stay outside the repo;
// never commit them). With several files: each alone, then all together in the order given. A directory
// `fuzz.ts --multi --save` wrote for an include tree is compared as that tree.
import { resolve } from "node:path";
import { isSavedCase, loadCase, treeCase } from "./include-tree.ts";
import { runCases } from "./lib.ts";

const args = process.argv.slice(2);
const given = args.filter((a) => !a.startsWith("--")).map((f) => resolve(f));
if (given.length === 0) {
  console.error("usage: bun harness/real.ts [--quiet] JOURNAL...");
  process.exit(2);
}
const trees = given.filter(isSavedCase).map((dir) => ({ name: dir, ...treeCase(loadCase(dir)) }));
const files = given.filter((path) => !isSavedCase(path));
const sets = files.length > 1 ? [...files.map((f) => [f]), files] : files.map((f) => [f]);
try {
  await runCases([...sets.map((paths) => ({ name: paths.join(" + "), paths })), ...trees], args.includes("--quiet"));
} finally {
  for (const tree of trees) tree.dispose();
}
