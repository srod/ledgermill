// A difference counted apart is one `fuzz.ts --booking` does not fail on, so each must be found alone and never with anything else.
import { afterAll, describe, expect, test } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { knownDifferences } from "./booking-known.ts";
import { compareAll, diffNumbers, firstDiff } from "./lib.ts";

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

async function compared(text: string, name: string, byValue = false) {
  const path = join(dir, `${name}.beancount`);
  writeFileSync(path, text);
  return { path, comparison: await compareAll([path], false, [], { byValue }) };
}

async function differences(text: string, name: string) {
  const { path, comparison } = await compared(text, name, true);
  return { raw: comparison.raw.status, known: await knownDifferences(path, comparison) };
}

/** The whole lot is sold as `-3`: the reference writes it `-3.00`, as the lot was bought. */
const otherDigits = `2026-01-02 *
  Assets:S  3.00 AAA {2 USD}
  Assets:C

2026-01-03 *
  Assets:S  -3 AAA {}
  Assets:C
`;

/** A lot bought and sold in one transaction, among others, leaves a lot of no units that a later sale lists. */
const zeroRow = `2026-01-02 *
  Assets:L  7 CCC {1 USD}
  Assets:L  0.5 CCC {1 USD}
  Assets:L  6 CCC {1 USD}
  Assets:C

2026-01-03 *
  Assets:L  -1 CCC {1 USD}
  Assets:L  -6 CCC {1 USD}
  Assets:C

2026-01-04 *
  Assets:L  -6.5 CCC {2026-01-02}
  Assets:L  -3 CCC {1 USD}
  Assets:C

2026-01-04 *
  Assets:L  3 CCC {2026-01-04}
  Assets:L  6 CCC {7.00 USD}
  Assets:L  -6 CCC {7.00 USD}
  Assets:C

2026-01-05 *
  Assets:L  6 CCC {1 USD}
  Assets:C

2026-01-05 *
  Assets:L  -1 CCC {USD}
  Assets:C

2026-01-06 *
  Assets:L  -5 CCC {}
  Assets:C
`;

/** Units left out beside a sale whose weight ledgermill rounds: a difference no count allows for. */
const roundedWeight = `2026-01-07 *
  Assets:S  0.5 ZZZ {1.25 USD}
  Assets:C

2026-01-08 *
  Assets:S  -0.5 ZZZ {1.25 USD}
  Assets:S  ZZZ {1.00 USD}
  Assets:C  -0.375 USD
`;

/** The reference cannot order a lot with no date and ends in a traceback. */
const crash = `option "booking_method" "FIFO"
${HEAD}2026-01-02 *
  Assets:S  5 AAA {2 USD}
  Assets:C

2026-01-03 *
  Assets:S  AAA {3 USD}
  Assets:C  -9 USD

2026-01-04 *
  Assets:S  -6 AAA {}
  Assets:C
`;

describe("known booking differences", () => {
  for (const [i, [name, body]] of Object.entries(known).entries()) {
    test(name, async () => {
      const alone = await differences(`${HEAD}${body}`, `alone-${i}`);
      expect(alone.raw).not.toBe("PASS");
      expect(alone.known).toEqual([name]);
    }, 30_000);
  }

  test("other digits pass by value, and only when asked", async () => {
    const byValue = (await compared(`${HEAD}${otherDigits}`, "digits", true)).comparison;
    expect([byValue.raw.status, byValue.digitsOnly]).toEqual(["PASS", true]);
    expect((await compared(`${HEAD}${otherDigits}`, "digits-exact")).comparison.raw.status).toBe("FAIL");
    const second = (await compared(`${HEAD}${otherDigits}\n${roundedWeight}`, "digits-second", true)).comparison;
    expect(second.raw.status).toBe("FAIL");
  }, 60_000);

  test("another value, or another order of rows, is a difference by value too", () => {
    const rows = (...quantities: string[]) => quantities.map((quantity) => ({ quantity }));
    const diff = (theirs: string[], ours: string[]) => diffNumbers(rows(...theirs), rows(...ours), firstDiff, { differed: false });
    expect(diff(["-3.00", "-0.0", "1E+1"], ["-3", "0", "10"])).toBeNull();
    expect(diff(["-3"], ["-3.01"])).not.toBeNull();
    expect(diff(["0.1"], ["0.1000000000000000000001"])).not.toBeNull();
    expect(diff(["-1.0", "-2"], ["-2.0", "-1"])).not.toBeNull();
  });

  test("rows of zero units are counted only when nothing else differs", async () => {
    const head = `${HEAD}2026-01-01 open Assets:L "LIFO"\n\n`;
    expect((await differences(`${head}${zeroRow}`, "zero")).known).toEqual(["a row of zero units for a lot bought and sold out in one transaction"]);
    expect((await differences(`${head}${zeroRow}\n${roundedWeight}`, "zero-second")).known).toBeNull();
  }, 60_000);

  test("a traceback is never read as accepted, and is counted apart", async () => {
    const { path, comparison } = await compared(crash, "crash", true);
    expect([comparison.raw.status, comparison.accepted]).toEqual(["FAIL", false]);
    expect(await knownDifferences(path, comparison)).toEqual(["the reference crashed"]);
  }, 30_000);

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
