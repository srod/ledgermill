// The mixed sets of `fuzz.ts --multi`: in each, a random hledger include tree (includes-fuzz.ts) and a random Beancount
// one (bean-tree-fuzz.ts) between each other in one manifest, compared as several ledgers (README, "Several ledgers").
import { join } from "node:path";
import { beanCaseFiles } from "./bean-includes.ts";
import { generatedBeanTree } from "./bean-tree-fuzz.ts";
import { type CaseFiles, saveCase, type TreeFile, treeCase } from "./include-tree.ts";
import { refusedSample, treeGenerator } from "./includes-fuzz.ts";
import {
  compareAll,
  count as countVerdict,
  counts as newCounts,
  countsLine,
  EXPECTED_SKIPS,
  type HoldingQuestion,
  type Query,
  skipReason,
  summarize,
  tallies,
  tally,
  unexpectedSkips,
} from "./lib.ts";
import { rng } from "./rng.ts";

/** A set costs far more than a flat one, and the release gate runs shards of 500. */
const COUNTS_PER_SET = 5;

/**
 * The Beancount tree of a set, moved to the days of the hledger tree, with the cash account one of its accounts, so that the
 * two ledgers tie on dates and share holdings. Its reference is the control tree where it has one.
 */
function beanSide(seed: number, index: number) {
  const tree = generatedBeanTree(seed, index);
  const through = Number(tree.date?.slice(-2));
  const day = 1 + ((through - 1) % 4);
  const moved = new Map([[1, 1], [through - 1, day], [through, day + 1]]);
  const move = (files: TreeFile[]) => files.map(({ name, text }) => ({
    name,
    text: text
      .replace(/2038-04-(\d\d)/g, (date, d: string) => {
        const to = moved.get(Number(d));
        if (to === undefined) throw new Error(`no day of the hledger tree for ${date}`);
        return `2026-01-0${to}`;
      })
      .replaceAll("Assets:Cash", "Assets:A"),
  }));
  const { manifest } = beanCaseFiles(tree);
  const { reference, starts } = beanCaseFiles(tree, !!tree.control);
  return { manifest: move(manifest), reference: move(reference), starts };
}

export type MixedTreeRun = {
  count: number;
  seed: number;
  saveDir: string | null;
  keep: boolean;
  saveSkipped: boolean;
  /** The `--value` and holdings questions of one set, drawn from `rand`. */
  questions: (rand: () => number) => { queries: Query[]; holdings: HoldingQuestion[] };
};

/**
 * Compare one mixed set per `COUNTS_PER_SET` of `count`, rounded up; print a summary, and set the exit code on a failure.
 * Set K of a seed is the same whatever the count.
 */
export async function fuzzMixedTrees({ count, seed, saveDir, keep, saveSkipped, questions }: MixedTreeRun): Promise<void> {
  // Streams of their own: the sets and trees a seed gives stay the same.
  const generate = treeGenerator(seed ^ 0x7f4a7c15);
  const own = rng(seed ^ 0x3c6ef372);
  const raw = newCounts();
  const t = tallies();
  let [full, invalid, refused] = [0, 0, 0];
  const sets = Math.ceil(count / COUNTS_PER_SET);
  for (let k = 0; k < sets; k++) {
    // Invalid trees stop at the first error; the fixed cases have those. So does a tree hledger refuses at a sample read
    // again, which the control tree, naming a file once, cannot: the include trees check that refusal.
    let hledger = generate();
    for (;;) {
      if (hledger.invalid !== null) invalid++;
      else {
        const stop = await refusedSample({ manifest: hledger.manifest, starts: hledger.starts, startOf: hledger.startOf });
        if (!stop) break;
        refused++;
        if (stop.verdict.status === "FAIL") {
          console.log(`FAIL mixed#${k} ${stop.verdict.note}\n${hledger.manifest.map((f) => `--- ${f.name}\n${f.text}`).join("")}`);
          process.exitCode = 1;
        }
      }
      hledger = generate();
    }
    const bean = beanSide(seed ^ 0x2545f491, k);
    let manifest = hledger.manifest;
    let after = 0;
    // In their own order, which the Beancount control tree follows.
    for (const file of bean.manifest) {
      const at = after + Math.floor(own() * (manifest.length - after + 1));
      manifest = [...manifest.slice(0, at), file, ...manifest.slice(at)];
      after = at + 1;
    }
    const files: CaseFiles = {
      manifest,
      reference: [...hledger.reference, ...bean.reference],
      starts: manifest.map((f) => f.name).filter((name) => hledger.starts.includes(name) || bean.starts.includes(name)),
      startOf: hledger.startOf,
    };
    const { queries, holdings } = questions(own);
    const made = treeCase(files);
    try {
      const compared = await compareAll(made.paths, false, queries, { holdings });
      countVerdict(raw, compared.raw);
      tally(compared, t);
      // No postings are compared when a reference rejects its ledger.
      if (compared.postings) full++;
      const verdict = summarize(compared);
      const unexpected = verdict.status === "SKIP" && !EXPECTED_SKIPS.has(skipReason(verdict.note));
      if (verdict.status === "FAIL" || unexpected) {
        const shown = manifest.map((f) => `--- ${f.name}\n${f.text}`).join("");
        console.log(`${unexpected ? "UNEXPECTED SKIP" : "FAIL"} mixed#${k} ${verdict.note}\nstarts: ${files.starts.join(" ")}\n${shown}`);
        process.exitCode = 1;
      }
      if (saveDir && (verdict.status === "FAIL" || (verdict.status === "SKIP" && (unexpected || saveSkipped)))) {
        saveCase(join(saveDir, `mixed-${seed}-${k}`), files, verdict.note);
      }
    } finally {
      if (keep) console.log(`mixed set ${k} kept in ${made.root}`);
      else made.dispose();
    }
  }
  const m = t.multi;
  console.log(`fuzz --multi mixed include trees (seed ${seed}): ${sets} sets, 1 per ${COUNTS_PER_SET} counts (hledger trees drawn again: ${invalid} invalid, ${refused} refused at a number sample), ${full} compared in full, raw ${countsLine(raw)}`);
  console.log(`  postings ${countsLine(m.postings)}; prices ${countsLine(m.prices)}; --cost ${countsLine(m.cost)}; --value ${countsLine(m.value)}; holdings ${countsLine(m.holdings)}`);
  const unexpected = unexpectedSkips(raw, m.postings, m.prices, m.cost, m.value, m.holdings);
  for (const [k, n] of Object.entries(unexpected)) console.log(`UNEXPECTED SKIP ${k} (${n}): a refusal not in EXPECTED_SKIPS (lib.ts)`);
  if ([raw, m.postings, m.prices, m.cost, m.value, m.holdings].some((c) => c.FAIL > 0) || Object.keys(unexpected).length > 0) process.exitCode = 1;
}
