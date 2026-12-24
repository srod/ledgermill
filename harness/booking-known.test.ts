// A difference counted apart is one `fuzz.ts --booking` does not fail on, so each must be found alone and never with anything else.
import { afterAll, describe, expect, test } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { knownDifferences } from "./booking-known.ts";
import { compareAll } from "./lib.ts";

const dir = mkdtempSync(join(tmpdir(), "booking-known-"));
afterAll(() => rmSync(dir, { recursive: true, force: true }));

const HEAD = `2026-01-01 open Assets:S
2026-01-01 open Assets:N "NONE"
2026-01-01 open Assets:C

`;
/** A transaction the reference rejects and ledgermill does too, at another line: never a known difference. */
const ANOTHER = `
2026-01-09 *
  Assets:S  -9 ZZZ {}
  Assets:C  9 USD
`;
const buy = `2026-01-02 *
  Assets:S  5 AAA {2 USD}
  Assets:C
`;

const known = {
  "a price in another currency than the cost: accepted": `2026-01-02 *
  Assets:S  4 AAA {1.25 EUR} @ 2.00 USD
  Assets:C
`,
  "a categorisation error on the transaction's line, not the posting's": `2026-01-02 *
  Assets:C  -1 USD
  Assets:C  -1 EUR
  Assets:S  1 AAA {2}
  Assets:C
`,
  "currency groups in another order next to a cost worked out": `2026-01-02 *
  Assets:S  -5 AAA {1.25 EUR}
  Assets:C

2026-01-03 *
  Assets:S  5 AAA {1.25}
  Assets:S  4 CCC {1 USD}
  Assets:C  -4 USD
  Assets:C  -6.25 EUR
`,
  "inferred-cost: a cost without a number under NONE": `2026-01-02 *
  Assets:N  5 AAA {2 USD}
  Assets:C

2026-01-03 *
  Assets:N  -1 AAA {}
  Assets:C  2 USD
`,
  "inferred-cost: several costs without a number": `${buy}
2026-01-03 *
  Assets:S  -1 AAA {}
  Assets:S  1 BBB {USD}
  Assets:C  -5 USD
`,
};

async function differences(text: string, name: string) {
  const path = join(dir, `${name}.beancount`);
  writeFileSync(path, text);
  const comparison = await compareAll([path], false, [], {});
  return { raw: comparison.raw.status, known: await knownDifferences(path, comparison) };
}

describe("known booking differences", () => {
  for (const [i, [name, body]] of Object.entries(known).entries()) {
    test(name, async () => {
      const alone = await differences(`${HEAD}${body}`, `alone-${i}`);
      expect(alone.raw).not.toBe("PASS");
      expect(alone.known).toEqual([name]);
    }, 30_000);
  }

  test("a journal with a second difference is not counted", async () => {
    // Units left out beside a sale that weighs more places than it was written with: the rows differ, which no count allows for.
    const second = `${HEAD}2026-01-02 *
  Assets:S  4 BBB {1.25 EUR} @ 2.00 USD
  Assets:S  0.5 AAA {1.25 USD}
  Assets:C

2026-01-03 *
  Assets:S  -0.5 AAA {1.25 USD}
  Assets:S  AAA {1.00 USD}
  Assets:C  -0.375 USD
`;
    expect((await differences(second, "second")).known).toBeNull();
  }, 30_000);

  test("a journal both reject the same way has nothing to count", async () => {
    expect((await differences(`${HEAD}${buy}${ANOTHER}`, "agrees")).known).toBeNull();
  }, 30_000);
});
