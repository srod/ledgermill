// A difference counted apart is one `fuzz.ts --booking` does not fail on, so each must be found alone and never with anything else.
import { afterAll, describe, expect, test } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { knownDifferences } from "./booking-known.ts";
import { bookingFuzzer } from "./booking.ts";
import { ALL_HIDDEN, compareAll, loadedBeancount } from "./lib.ts";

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

async function compared(text: string, name: string) {
  const path = join(dir, `${name}.beancount`);
  writeFileSync(path, text);
  return { path, comparison: await compareAll([path], false, []) };
}

async function differences(text: string, name: string) {
  const { path, comparison } = await compared(text, name);
  return { raw: comparison.raw.status, known: await knownDifferences(path, comparison) };
}

/** One lot bought at a cost written `1.25`, then at one worked out as `1.250000`: a sale's row takes the later digits. */
const laterDigits = `2026-01-02 *
  Assets:S  2 AAA {1.25 USD, 2026-01-02}
  Assets:C

2026-01-02 *
  Assets:S  2 AAA {}
  Assets:C  -2.500000 USD

2026-01-03 *
  Assets:S  -1 AAA {}
  Assets:C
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

  test("a lot bought again at a cost with more digits passes exactly", async () => {
    const { comparison } = await compared(`${HEAD}${laterDigits}`, "digits");
    expect(comparison.raw).toEqual({ status: "PASS", note: "" });
    expect(comparison.cost?.status).toBe("PASS");
    expect(comparison.beanHoldings?.map((h) => h.verdict.status)).not.toContain("FAIL");
  }, 30_000);

  test("a traceback is never read as accepted, and is counted apart", async () => {
    const { path, comparison } = await compared(crash, "crash");
    expect([comparison.raw.status, comparison.accepted]).toEqual(["FAIL", false]);
    expect(await knownDifferences(path, comparison)).toEqual(["the reference crashed"]);
  }, 30_000);

  test("generated invalid sales leave journals with undated lots comparable", async () => {
    const { text, meantValid } = bookingFuzzer(1622).journal();
    const { transactions } = loadedBeancount("generated.beancount", text);
    expect(transactions.some((t) => t.postings.some((p) => p.amounts.some((a) => a.lot?.date === null)))).toBe(true);
    expect(meantValid).toBe(false);

    const { comparison } = await compared(text, "generated");
    expect(comparison.raw).toEqual({ status: "PASS", note: "both fail, same first error" });
    expect(comparison.accepted).toBe(false);
  }, 30_000);

  test("both reject a sale that selects an undated lot by date", async () => {
    const undated = `2026-01-01 *
  Assets:S  ZZZ {1.00 USD}
  Assets:C  -5 USD

2026-01-01 *
  Assets:S  -5 ZZZ {2026-01-01}
  Assets:C  5 USD

`;
    const { path, comparison } = await compared(`${HEAD}${undated}`, "undated");
    expect(comparison.raw).toEqual({ status: "PASS", note: "both fail, same first error" });
    expect(comparison.accepted).toBe(false);
    expect(await knownDifferences(path, comparison)).toBeNull();
  }, 30_000);

  test("a known difference cannot hide an extra loss of transactions", async () => {
    // The reference keeps this transaction with unbooked postings; ledgermill drops it.
    const earlier = `2026-01-01 *
  Assets:S  ZZZ @@ USD
  Assets:C
  Assets:S  USD

`;
    const second = `${HEAD}${earlier}${known["no units at a cost, beside the error of another currency group"]}`;
    const { path, comparison } = await compared(second, "second");
    expect(comparison.raw.status).toBe("FAIL");
    expect(comparison.raw.note.startsWith(ALL_HIDDEN)).toBe(true);
    expect(comparison.formatCheck?.verdict.status).toBe("PASS");
    expect(await knownDifferences(path, comparison)).toBeNull();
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
