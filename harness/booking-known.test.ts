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
  "no units at a cost, beside the error of another currency group": `2026-01-02 *
  Assets:S  0 BBB {2 EUR}
  Assets:C  0 EUR
  Assets:S  1 CCC {USD}
  Assets:S  1 DDD {USD}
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

/** One lot bought at a cost written `1.25`, then at one worked out as `1.250000`: a sale's row takes the later digits, ledgermill's the first. */
const otherDigits = `2026-01-02 *
  Assets:S  2 AAA {1.25 USD, 2026-01-02}
  Assets:C

2026-01-02 *
  Assets:S  2 AAA {}
  Assets:C  -2.500000 USD

2026-01-03 *
  Assets:S  -1 AAA {}
  Assets:C
`;

/** A lot with its units left out and no date: the reference gives it none, ledgermill the transaction's. No count allows for it. */
const undated = `2026-01-07 *
  Assets:S  ZZZ {1.00 USD}
  Assets:C  -5 USD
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
    const second = (await compared(`${HEAD}${otherDigits}\n${undated}`, "digits-second", true)).comparison;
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

  test("a traceback is never read as accepted, and is counted apart", async () => {
    const { path, comparison } = await compared(crash, "crash", true);
    expect([comparison.raw.status, comparison.accepted]).toEqual(["FAIL", false]);
    expect(await knownDifferences(path, comparison)).toEqual(["the reference crashed"]);
  }, 30_000);

  test("a journal with a second difference is not counted", async () => {
    // An earlier one: the sale names the date of a lot which the reference left undated, so it finds no lot and ledgermill takes it.
    const earlier = `2026-01-01 *
  Assets:S  ZZZ {1.00 USD}
  Assets:C  -5 USD

2026-01-01 *
  Assets:S  -5 ZZZ {2026-01-01}
  Assets:C  5 USD

`;
    const second = `${HEAD}${earlier}${known["no units at a cost, beside the error of another currency group"]}`;
    expect((await differences(second, "second")).known).toBeNull();
  }, 30_000);

  test("units left out which round to zero are no units too", async () => {
    const rounded = `${HEAD}2026-01-02 *
  Assets:S  2.0 BBB {2.00 EUR}
  Assets:S  BBB {1.00 EUR}
  Assets:C  -4.01 EUR
  Assets:S  1 CCC {USD}
  Assets:S  1 DDD {USD}
  Assets:C  -5 USD
`;
    expect((await differences(rounded, "rounded-zero")).known).toEqual(["no units at a cost, beside the error of another currency group"]);
  }, 30_000);

  test("a journal both reject the same way has nothing to count", async () => {
    expect((await differences(`${HEAD}${buy}${ANOTHER}`, "agrees")).known).toBeNull();
  }, 30_000);
});
