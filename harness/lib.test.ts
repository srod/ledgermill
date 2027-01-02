// bun test harness/lib.test.ts (needs the wasm built into pkg/, like the harness itself)
import { afterEach, describe, expect, test } from "bun:test";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import {
  type Comparison,
  counts,
  countsLine,
  skipReason,
  unexpectedSkips,
  beanHoldingQuestions,
  beanValueQueries,
  compareAll,
  beanFormatLine,
  compareFormat,
  designDifference,
  hasMultilineString,
  hasOneIndent,
  likeBeanFormat,
  sameWithoutWhitespace,
  compareBeanCost,
  compareBeanHoldings,
  compareBeanPrices,
  compareBeanValue,
  decodeCell,
  oursAsExactRows,
  tallies,
  tally,
  compareCost,
  compareHoldings,
  comparePlainledger,
  currencyQuery,
  decimalSum,
  decodeBalance,
  diffHoldingRows,
  holdingQuestions,
  holdingsInOrder,
  localToday,
  LOADS,
  unstableMethods,
  oursAsRows,
  compareFirstError,
  compareRejection,
  compareValue,
  firstHledgerError,
  csvAccount,
  decimalString,
  decodeCsv,
  decodeHledgerPostings,
  decodePrices,
  diffPostings,
  diffPrices,
  givenName,
  rateCommodity,
  firstBeancountError,
  listsComparable,
  firstDiff,
  priceLines,
  summarize,
  valueQueries,
  projectBeancount,
  projectFlatPostings,
  projectHledger,
  withoutTrailingZeros,
  alignTo,
  attributePrices,
  beancountRoot,
  diffSetHoldings,
  inSetOrder,
  expectedFirstError,
  isMultiLedger,
  ledgersOf,
  manifestIndex,
  mergeLists,
  mergeOrder,
  setHoldingQuestions,
  splitLists,
  sumHoldingRows,
  summedShape,
  thinQueries,
  runBeancountTool,
} from "./lib.ts";

test("decimalString keeps places and sign exactly", () => {
  expect(decimalString(-1250n, 2)).toBe("-12.50");
  expect(decimalString(5n, 3)).toBe("0.005");
  expect(decimalString(0n, 2)).toBe("0.00");
  expect(decimalString(12n, 0)).toBe("12");
  expect(decimalString(123456789012345678901234567n, 2)).toBe("1234567890123456789012345.67");
});

const tx = (mantissa: string, places: number) =>
  `[{"tdate":"2026-01-01","tstatus":"Cleared","tdescription":"x","tcomment":" c \\n","tsourcepos":[{"sourceName":"/a/b.journal","sourceLine":1},{"sourceName":"/a/b.journal","sourceLine":3}],` +
  `"tpostings":[{"paccount":"a","ptype":"RegularPosting","pcomment":"","pamount":[{"acommodity":"EUR","aquantity":{"decimalMantissa":${mantissa},"decimalPlaces":${places},"floatingPoint":0}}]}]}]`;

test("projectHledger reads big and scientific mantissas exactly", () => {
  const [t] = projectHledger(tx("1.0e20", 2));
  expect(t?.postings[0]?.amounts[0]?.quantity).toBe("1000000000000000000.00");
  const [u] = projectHledger(tx("123456789012345678901", 0));
  expect(u?.postings[0]?.amounts[0]?.quantity).toBe("123456789012345678901");
  expect(u?.status).toBe("*");
  expect(u?.comment).toBe("c");
});

test("firstDiff names the first differing path", () => {
  expect(firstDiff({ a: [1, 2] }, { a: [1, 2] })).toBeNull();
  expect(firstDiff({ a: [1, { b: "x" }] }, { a: [1, { b: "y" }] })).toBe('.a[1].b: hledger="x" ours="y"');
  expect(firstDiff([1], [1, 2])).toBe("(root): length hledger=1 ours=2");
});

test("decodeCsv reads a quoted comma, a doubled quote and a newline in one field", () => {
  expect(decodeCsv('a,b\r\n"x, ""y""\nz",2\r\n')).toEqual([
    ["a", "b"],
    ['x, "y"\nz', "2"],
  ]);
});

test("decodeCsv takes CRLF and LF rows alike, with or without a final newline", () => {
  expect(decodeCsv("a,b\r\n1,2")).toEqual([["a", "b"], ["1", "2"]]);
  expect(decodeCsv("a,b\n1,\n")).toEqual([["a", "b"], ["1", ""]]);
});

const ENTRIES = "id,type,filename,lineno,date,flag,payee,narration";
const POSTINGS =
  "id,account,posting_flag,number,currency,cost_number,cost_currency,cost_date,cost_label,number(price),currency(price),filename,lineno";

test("projectBeancount trims the padding bean-query puts around numbers", () => {
  const entries = `${ENTRIES}\r\nt1,transaction,/a/b.beancount,4,2026-01-02,*,,pay\r\n`;
  const postings =
    `${POSTINGS}\r\n` +
    "t1,Assets:A,,   1   ,STK,  10.50  ,EUR,2026-01-02,,   2   ,EUR,/a/b.beancount,5\r\n";
  const [t] = projectBeancount(entries, postings);
  const amount = t?.postings[0]?.amounts[0];
  expect(amount?.quantity).toBe("1");
  expect(amount?.lot?.cost?.quantity).toBe("10.50");
  expect(amount?.cost).toEqual({ kind: "unit", amount: { commodity: "EUR", quantity: "2" } });
});

test("projectBeancount keeps a quoted narration with a comma, a quote and a newline", () => {
  const entries = `${ENTRIES}\r\nt1,transaction,b.beancount,4,2026-01-02,*,"Pay, Ltd","say ""hi""\nthere"\r\n`;
  const [t] = projectBeancount(entries, `${POSTINGS}\r\n`);
  expect(t?.payee).toBe("Pay, Ltd");
  expect(t?.description).toBe('say "hi"\nthere');
});

test("projectBeancount starts at the header when errors come first", () => {
  const noise = "/a/b.beancount:4: Transaction does not balance: (-0.4 EUR)\n\n   2026-01-02 * \"x\"\n\n";
  const entries = `${noise}${ENTRIES}\r\nt1,transaction,b.beancount,4,2026-01-02,*,,x\r\n`;
  const postings = `${noise}${POSTINGS}\r\nt1,Assets:A,,10,EUR,,,,,,,b.beancount,5\r\n`;
  const [t] = projectBeancount(entries, postings);
  expect(t?.description).toBe("x");
  expect(t?.postings.length).toBe(1);
  expect(() => projectBeancount("nothing here", postings)).toThrow("no CSV header");
});

test("projectBeancount keeps a transaction that has no postings", () => {
  const entries = `${ENTRIES}\r\nt1,transaction,b.beancount,4,2026-01-02,*,,empty\r\nt2,transaction,b.beancount,6,2026-01-03,!,,full\r\n`;
  const postings = `${POSTINGS}\r\nt2,Assets:A,,1,EUR,,,,,,,b.beancount,7\r\n`;
  const txs = projectBeancount(entries, postings);
  expect(txs.map((t) => t.postings.length)).toEqual([0, 1]);
  expect(txs[1]?.status).toBe("!");
});

test("projectBeancount keeps two postings with the same id and line (a sale over several lots)", () => {
  const entries = `${ENTRIES}\r\nt1,transaction,b.beancount,14,2026-01-10,*,,sell\r\n`;
  const postings =
    `${POSTINGS}\r\n` +
    "t1,Assets:Stock,,-1,BTC,10,EUR,2026-01-02,,,,b.beancount,15\r\n" +
    "t1,Assets:Stock,,-1,BTC,30,EUR,2026-01-03,,,,b.beancount,15\r\n";
  const [t] = projectBeancount(entries, postings);
  expect(t?.postings.map((p) => [p.line, p.amounts[0]?.lot?.cost?.quantity])).toEqual([
    [15, "10"],
    [15, "30"],
  ]);
});

const FLAT = "date,flag,payee,narration,account,number,currency,filename,lineno";

test("projectFlatPostings trims numbers and leaves a missing payee out, keeping rows in the order given", () => {
  const csv =
    `${FLAT}\r\n` +
    "2026-01-04,*,,pay,Assets:A,   8.50   ,EUR,/a/b.beancount,28\r\n" +
    '2026-01-05,!,"Shop, Ltd","say ""hi""",Assets:B,  -1  ,BTC,/a/b.beancount,36\r\n' +
    '2026-01-05,!,"Shop, Ltd","say ""hi""",Assets:B,  -2  ,BTC,/a/b.beancount,36\r\n';
  expect(projectFlatPostings(csv)).toEqual([
    { date: "2026-01-04", flag: "*", narration: "pay", account: "Assets:A", kind: "regular", number: "8.50", currency: "EUR", file: "/a/b.beancount", line: 28 },
    { date: "2026-01-05", flag: "!", payee: "Shop, Ltd", narration: 'say "hi"', account: "Assets:B", kind: "regular", number: "-1", currency: "BTC", file: "/a/b.beancount", line: 36 },
    { date: "2026-01-05", flag: "!", payee: "Shop, Ltd", narration: 'say "hi"', account: "Assets:B", kind: "regular", number: "-2", currency: "BTC", file: "/a/b.beancount", line: 36 },
  ]);
});

test("projectFlatPostings starts at the header when errors come first and takes an empty result", () => {
  const noise = "/a/b.beancount:4: Transaction does not balance: (-0.4 EUR)\n\n";
  expect(projectFlatPostings(`${noise}${FLAT}\r\n`)).toEqual([]);
  expect(() => projectFlatPostings("nothing here")).toThrow("no CSV header");
});

test("firstBeancountError takes the file and line of the first error, not the copy of the directive under it", () => {
  const output =
    "/tmp/a dir/check-order.beancount:39: Invalid account name: Foo:Bad\n\n   2026-01-03 open Foo:Bad\n\n" +
    "/tmp/a dir/check-order.beancount:0: Unbalanced pushed tag: 'left-open'\n";
  expect(firstBeancountError(output)).toEqual({ file: "check-order.beancount", line: 39 });
});

test("firstBeancountError reads a file-level error on line 0 and the include error on <load>", () => {
  expect(firstBeancountError("b.beancount:0: Unbalanced pushed tag: 'x'\n")).toEqual({ file: "b.beancount", line: 0 });
  expect(firstBeancountError('<load>:0: File glob "other.beancount" does not match any files\n')).toEqual({
    file: "<load>",
    line: 0,
  });
});

test("firstBeancountError skips the indented copy of a directive that looks like FILE:LINE and finds nothing in plain text", () => {
  expect(firstBeancountError("   2026-01-03 balance Assets:A  1 EUR: 5: x\n")).toBeNull();
  expect(firstBeancountError("")).toBeNull();
});

const finding = (file: string, line: number, severity: "error" | "warning" = "error", code = "assertion-failed") => ({
  code,
  severity,
  file,
  line,
  message: code,
  details: {},
});
const ref = (file: string, line: number) => ({ message: `${file}:${line}: x`, first: { file, line } });

test("compareFirstError passes on the same basename and line, fails on another line or no error", () => {
  expect(compareFirstError(ref("a.beancount", 5), [finding("/x/a.beancount", 5)], []).status).toBe("PASS");
  expect(compareFirstError(ref("a.beancount", 5), [finding("/x/a.beancount", 6)], []).status).toBe("FAIL");
  expect(compareFirstError(ref("a.beancount", 5), [finding("/x/b.beancount", 5)], []).status).toBe("FAIL");
  expect(compareFirstError(ref("a.beancount", 5), [], []).status).toBe("FAIL");
  // Only our first error counts.
  expect(compareFirstError(ref("a.beancount", 5), [finding("a.beancount", 6), finding("a.beancount", 5)], []).status).toBe("FAIL");
});

test("compareFirstError skips only a missing document that we read and warned about", () => {
  const warning = { ...finding("a.beancount", 2, "warning", "ignored-syntax"), details: { construct: "document" } };
  const missing = { message: 'a.beancount:2: File does not exist: "/x.pdf"', first: { file: "a.beancount", line: 2 } };
  expect(compareFirstError(missing, [], [warning]).status).toBe("SKIP");
  expect(compareFirstError(ref("a.beancount", 2), [], [warning]).status).toBe("FAIL");
  // With other errors behind the missing file, ours is compared with the first of those.
  const behind = { ...missing, firstOther: { file: "a.beancount", line: 9 } };
  expect(compareFirstError(behind, [finding("a.beancount", 9)], [warning]).status).toBe("PASS");
  expect(compareFirstError(behind, [finding("a.beancount", 2)], [warning]).status).toBe("FAIL");
  expect(compareFirstError(behind, [], [warning]).status).toBe("FAIL");
  expect(compareFirstError({ ...missing, firstOther: null }, [], [warning]).status).toBe("SKIP");
});

test("firstBeancountError can skip the errors a pattern names", () => {
  const output = 'a.beancount:2: File does not exist: "/x.pdf"\na.beancount:9: Duplicate entry: x\n';
  expect(firstBeancountError(output, /: File does not exist/)).toEqual({ file: "a.beancount", line: 9 });
});

test("listsComparable diffs bean-query's lists only for booked files whose rejected transactions it leaves out too", () => {
  const f = (code: string, reason?: string) => ({ ...finding("a.beancount", 3, "error", code), details: { reason } });
  expect(listsComparable([f("unused-pad"), f("assertion-failed"), f("unbalanced-transaction")])).toBe(true);
  expect(listsComparable([f("booking-error", "ambiguous-auto-posting")])).toBe(true);
  expect(listsComparable([f("booking-error", "cost-and-price-currencies-differ")])).toBe(true);
  expect(listsComparable([f("booking-error", "cost-and-price-currencies-differ"), f("booking-error", "not-enough-lots")])).toBe(false);
  expect(listsComparable([f("booking-error", "zero-amount-at-cost")])).toBe(true);
  // Both keep a negative price's transaction only when the posting (line 3) has a cost.
  const negative = [f("booking-error", "negative-price")];
  expect(listsComparable(negative, "\n\n  Assets:S  1 AAA {2 EUR} @ -9 EUR\n")).toBe(true);
  expect(listsComparable(negative, "\n\n  Assets:S  1 AAA @ -9 EUR ; {2 EUR} @\n")).toBe(false);
  expect(listsComparable([f("booking-error", "ambiguous-lot-match")])).toBe(false);
  expect(listsComparable([f("account-not-open"), f("parse-error")])).toBe(false);
  for (const code of ["invalid-account-name", "unbalanced-push", "duplicate-metadata"]) expect(listsComparable([f(code)])).toBe(false);
});

test("firstHledgerError reads the file and line of a parse error or a failed assertion", () => {
  const stderr = "hledger: Error: /tmp/x/a b.journal:6:12:\n  | 2026-01-02 t\n6 |     a  5 EUR = 99 EUR\n";
  expect(firstHledgerError(stderr)).toEqual({ file: "a b.journal", line: 6 });
});

test("firstHledgerError takes the first line of a range for a transaction that does not balance", () => {
  expect(firstHledgerError("hledger: Error: /tmp/x/b.journal:5-7:\n5 | 2026-01-02 t\n")).toEqual({ file: "b.journal", line: 5 });
  // A conversion posting with a cost: the range has no last colon.
  expect(firstHledgerError("hledger: Error: /tmp/x/c.journal:2-4\nConversion postings must not have a cost:\n")).toEqual({
    file: "c.journal",
    line: 2,
  });
});

test("firstHledgerError gives null for an error that names no position", () => {
  expect(firstHledgerError("hledger: Error: Balance assignments and custom posting dates may not be combined.\n\n2026-01-01 t\n")).toBeNull();
  expect(firstHledgerError("")).toBeNull();
});

const failure = (file: string, line: number, code = "assertion-failed") =>
  finding(file, line, "error", code);

test("compareRejection passes on the same basename and line, and fails on another line or file", () => {
  const ref = { message: "hledger: Error: /a/x.journal:6:12:", first: { file: "x.journal", line: 6 } };
  expect(compareRejection(ref, [failure("/other/dir/x.journal", 6)]).status).toBe("PASS");
  expect(compareRejection(ref, [failure("x.journal", 2)]).status).toBe("FAIL");
  expect(compareRejection(ref, [failure("y.journal", 6)]).status).toBe("FAIL");
  // Only the first error counts: hledger stops there.
  expect(compareRejection(ref, [failure("x.journal", 2), failure("x.journal", 6)]).status).toBe("FAIL");
});

test("compareRejection fails when we report no error, skips an error we cannot read yet, and matches 'both fail' without a position", () => {
  const ref = { message: "boom", first: { file: "x.journal", line: 1 } };
  expect(compareRejection(ref, []).status).toBe("FAIL");
  expect(compareRejection(ref, [failure("x.journal", 1, "unsupported-syntax")]).status).toBe("SKIP");
  expect(compareRejection({ message: "boom", first: null }, [failure("x.journal", 3)]).status).toBe("PASS");
});

test("withoutTrailingZeros keeps the value and drops only decimal zeros", () => {
  expect(withoutTrailingZeros("1.00")).toBe("1");
  expect(withoutTrailingZeros("-0.50")).toBe("-0.5");
  expect(withoutTrailingZeros("100")).toBe("100");
  expect(withoutTrailingZeros("0.00")).toBe("0");
});

test("priceLines reads the date, the commodity priced and the commodity of the price", () => {
  const text = [
    "P 2026-01-05 X 2 EUR",
    "P 2026/1/6 10:30 $ 1,000.50 USD",
    'P 2026.01.07 "A B" 3 "C D"',
    "P 2026-01-08 EUR 0.5 €",
    "P 2026-01-09 Y 2",
    "P 2026-02-30 X 2 EUR", // not a date
    "P 01-05 X 2 EUR", // no year
    "; P 2026-01-05 X 2 EUR",
  ].join("\n");
  expect(priceLines([text])).toEqual([
    { date: "2026-01-05", from: "X", to: "EUR" },
    { date: "2026-01-06", from: "$", to: "USD" },
    { date: "2026-01-07", from: "A B", to: "C D" },
    { date: "2026-01-08", from: "EUR", to: "€" },
    { date: "2026-01-09", from: "Y", to: "" },
  ]);
});

test("valueQueries asks the day before the first price, each price date and 30 days after the last, in four commodities", () => {
  const queries = valueQueries(["P 2026-01-05 X 2 GBP\nP 2026-01-09 Y 3 EUR\n"]);
  expect([...new Set(queries.map((q) => q.date))]).toEqual(["2026-01-04", "2026-01-05", "2026-01-09", "2026-02-08"]);
  expect([...new Set(queries.map((q) => q.commodity))]).toEqual(["EUR", "USD", "GBP", "X"]);
  expect(queries).toHaveLength(16);
});

test("valueQueries spreads six dates over many price dates, crosses a year and a leap day, and asks nothing without a price", () => {
  const lines = Array.from({ length: 10 }, (_, i) => `P 2026-01-${String(i + 1).padStart(2, "0")} X 2 EUR`);
  const dates = [...new Set(valueQueries([lines.join("\n")]).map((q) => q.date))];
  expect(dates).toEqual(["2025-12-31", "2026-01-01", "2026-01-02", "2026-01-04", "2026-01-06", "2026-01-08", "2026-01-10", "2026-02-09"]);
  const leap = [...new Set(valueQueries(["P 2024-02-29 X 2 EUR"]).map((q) => q.date))];
  expect(leap).toEqual(["2024-02-28", "2024-02-29", "2024-03-30"]);
  expect(valueQueries(["2026-01-05 t\n    a  1 X\n    b\n"])).toEqual([]);
});

const pass = { status: "PASS", note: "" } as const;
test("summarize shows the worst verdict and says whether it came from --cost or --value", () => {
  const all: Comparison = {
    raw: pass,
    cost: pass,
    values: [{ query: { date: "2026-01-01", commodity: "EUR" }, verdict: pass }],
    postings: pass,
    prices: pass,
    holdings: [{ question: { end: null, commodity: "EUR" }, verdict: pass }],
    plainledger: null,
  };
  expect(summarize(all)).toEqual(pass);
  const skipped: Comparison = { ...all, cost: { status: "SKIP", note: "unsupported: cost-conversion-postings" } };
  expect(summarize(skipped)).toEqual({ status: "SKIP", note: "cost: unsupported: cost-conversion-postings" });
  const failed: Comparison = {
    ...skipped,
    values: [{ query: { date: "2026-01-01", commodity: "EUR" }, verdict: { status: "FAIL", note: "[0].x: hledger=1 ours=2" } }],
  };
  expect(summarize(failed)).toEqual({ status: "FAIL", note: "value=2026-01-01,EUR: [0].x: hledger=1 ours=2" });
  expect(summarize({ raw: { status: "FAIL", note: "raw difference" }, cost: null, values: [], postings: null, prices: null, holdings: [], plainledger: null })).toEqual({
    status: "FAIL",
    note: "raw difference",
  });
  expect(summarize({ ...all, postings: { status: "FAIL", note: "[1].number: hledger=\"5.00\" ours=\"5\"" } })).toEqual({
    status: "FAIL",
    note: 'postings: [1].number: hledger="5.00" ours="5"',
  });
  expect(summarize({ ...all, prices: { status: "FAIL", note: "length hledger=2 ours=1" } })).toEqual({
    status: "FAIL",
    note: "prices: length hledger=2 ours=1",
  });
  expect(
    summarize({
      ...all,
      holdings: [{ question: { end: "2026-05-01", commodity: "USD" }, verdict: { status: "FAIL", note: "a [X] units: hledger=1 ours=2" } }],
    }),
  ).toEqual({ status: "FAIL", note: "holdings end=2026-05-01 in USD: a [X] units: hledger=1 ours=2" });
});

// These two run hledger (on PATH, like the rest of the harness) on probes of the spec.
const probe = (name: string) => join(import.meta.dir, "../spec/hledger/probes", `${name}.journal`);
test("compareCost and compareValue pass on probes, and a refusal of ours is a SKIP", async () => {
  expect((await compareCost([probe("cost-lots")])).status).toBe("PASS");
  expect((await compareValue([probe("value-p-latest")], { date: "2026-01-05", commodity: "EUR" })).status).toBe("PASS");
  expect(await compareCost([probe("conversion-several")])).toEqual({ status: "SKIP", note: "unsupported: cost-conversion-postings" });
});

// ───────────── postings and prices ─────────────
test("csvAccount reads the kind from the brackets and strips one pair", () => {
  expect(csvAccount("a:b")).toEqual({ account: "a:b", kind: "regular" });
  expect(csvAccount("(v)")).toEqual({ account: "v", kind: "virtual" });
  expect(csvAccount("[bv]")).toEqual({ account: "bv", kind: "balanced-virtual" });
  expect(csvAccount("(((g)))")).toEqual({ account: "((g))", kind: "virtual" });
  expect(csvAccount("()")).toEqual({ account: "", kind: "virtual" });
  // brackets that do not match at both ends make a regular name
  expect(csvAccount("(a) b")).toEqual({ account: "(a) b", kind: "regular" });
  expect(csvAccount("a (b)")).toEqual({ account: "a (b)", kind: "regular" });
  expect(csvAccount("[x)")).toEqual({ account: "[x)", kind: "regular" });
});

test("givenName finds the name we were given: the same absolute path, or a relative one at the end of the resolved path", () => {
  expect(givenName("/tmp/a.journal", ["/tmp/a.journal", "/tmp/b.journal"])).toBe("/tmp/a.journal");
  expect(givenName("/work/dir/./a.journal", ["./a.journal"])).toBe("./a.journal");
  expect(givenName("/work/dir/../x/a.journal", ["../x/a.journal", "a.journal"])).toBe("../x/a.journal");
  expect(() => givenName("/other/c.journal", ["a.journal"])).toThrow("none of");
});

const HEAD = "txnidx,date,date2,status,code,description,comment,account,amount,commodity,credit,debit,posting-status,posting-comment";
const row = (idx: number, date: string, status: string, description: string, comment: string, account: string, amount: string, commodity: string) =>
  [idx, date, "", status, "", description, comment, account, amount, commodity, "", "", "", ""].map((f) => (/[",\n]/.test(String(f)) ? `"${String(f).replaceAll('"', '""')}"` : f)).join(",");

test("decodeHledgerPostings takes the location from the last line of a multi-line comment and resolves the file", () => {
  const csv = [
    HEAD,
    row(1, "2026-01-05", "*", "Shop | a, b", 'note\nlocation: fake\nlocation: /w/a.journal:3-8', "expenses:food", "10.50", "EUR"),
    row(1, "2026-01-05", "*", "Shop | a, b", 'note\nlocation: fake\nlocation: /w/a.journal:3-8', "(v)", "1,5", ""),
    row(3, "2026-01-06", "!", "x", "location: /w/sp ace:d-1/a b:3-4.journal:10-12", "[bv]", "-2", "A B"),
  ].join("\n");
  const rows = decodeHledgerPostings(csv, ["/w/a.journal", "/w/sp ace:d-1/a b:3-4.journal"]);
  expect(rows).toEqual([
    { txn: 1, date: "2026-01-05", status: "*", description: "Shop | a, b", account: "expenses:food", kind: "regular", number: "10.50", commodity: "EUR", file: "/w/a.journal", first: 3, last: 8 },
    { txn: 1, date: "2026-01-05", status: "*", description: "Shop | a, b", account: "v", kind: "virtual", number: "1.5", commodity: "", file: "/w/a.journal", first: 3, last: 8 },
    { txn: 3, date: "2026-01-06", status: "!", description: "x", account: "bv", kind: "balanced-virtual", number: "-2", commodity: "A B", file: "/w/sp ace:d-1/a b:3-4.journal", first: 10, last: 12 },
  ]);
});

test("diffPostings compares every field exactly and checks that the line is inside the transaction and never goes back", () => {
  const theirs = decodeHledgerPostings(
    [HEAD, row(1, "2026-01-05", "*", "x", "location: /w/a.journal:3-8", "a", "10.50", "EUR"), row(1, "2026-01-05", "*", "x", "location: /w/a.journal:3-8", "b", "-10.50", "EUR")].join("\n"),
    ["/w/a.journal"],
  );
  const mine = (over: Record<string, unknown> = {}, over2: Record<string, unknown> = {}) => [
    { date: "2026-01-05", flag: "*", narration: "x", account: "a", kind: "regular", number: "10.50", currency: "EUR", file: "/w/a.journal", line: 5, ...over },
    { date: "2026-01-05", flag: "*", narration: "x", account: "b", kind: "regular", number: "-10.50", currency: "EUR", file: "/w/a.journal", line: 6, ...over2 },
  ];
  expect(diffPostings(theirs, mine())).toBeNull();
  expect(diffPostings(theirs, mine({ number: "10.5" }))).toBe('[0].number: hledger="10.50" ours="10.5"');
  expect(diffPostings(theirs, mine({}, { kind: "virtual" }))).toBe('[1].kind: hledger="regular" ours="virtual"');
  expect(diffPostings(theirs, mine({ file: "/w/b.journal" }))).toContain("[0].file");
  expect(diffPostings(theirs, mine({ flag: "" }))).toContain("[0].flag");
  expect(diffPostings(theirs, mine({ payee: "p" }))).toContain("[0].payee");
  expect(diffPostings(theirs, mine({ line: 3 }))).toBe("[0].line: 3 is outside 4..=8 (x)");
  expect(diffPostings(theirs, mine({}, { line: 9 }))).toBe("[1].line: 9 is outside 4..=8 (x)");
  expect(diffPostings(theirs, mine({ line: 7 }, { line: 6 }))).toBe("[1].line: 6 goes back inside a transaction (after 7)");
  expect(diffPostings(theirs, mine().slice(0, 1))).toBe("length hledger=2 ours=1");
});

test("rateCommodity reads the commodity of a first-run row whichever side it is on, quotes kept", () => {
  expect(rateCommodity("P 2026-01-01 USD 0.8 EUR")).toBe("EUR");
  expect(rateCommodity("P 2026-01-01 USD $0.8")).toBe("$");
  expect(rateCommodity("P 2026-01-01 USD EUR 0,8")).toBe("EUR");
  expect(rateCommodity("P 2026-01-01 USD -3 EUR")).toBe("EUR");
  expect(rateCommodity('P 2026-01-05 "ACME INC" 12.5 "Big Bank Ltd"')).toBe('"Big Bank Ltd"');
  expect(rateCommodity("P 2026-01-17  3 EUR")).toBe("EUR");
  expect(rateCommodity("P 2026-01-08 USD 3")).toBe("");
  expect(rateCommodity("P 2026-01-08 USD 1.234,5")).toBe("");
  expect(rateCommodity("P 2026-01-07 AAA ,5")).toBe(",");
  expect(rateCommodity("P 2026-01-07 AAA ,-12.5")).toBe(",");
});

test("decodePrices keeps the carriage return that is part of a commodity at the end of a file", () => {
  expect(decodePrices("P 2026-01-01 EUR 2 USD\r\n")).toEqual([{ date: "2026-01-01", commodity: "EUR", rate: { commodity: "USD\r", quantity: "2" } }]);
});

test("decodePrices reads quoted names, an empty first commodity, a bare rate, a negative rate and the commodity `,`", () => {
  const text = [
    'P 2026-01-05 "ACME INC" 12.5 "Big Bank Ltd"',
    "P 2026-01-17  3 EUR",
    "P 2026-01-08 USD 3",
    "P 2026-01-19 USD -3 EUR",
    "P 2026-01-01 USD 0.123456789012345678901234 €",
    "P 2026-01-07 AAA 5 ,",
    "",
  ].join("\n");
  expect(decodePrices(text)).toEqual([
    { date: "2026-01-05", commodity: "ACME INC", rate: { commodity: "Big Bank Ltd", quantity: "12.5" } },
    { date: "2026-01-17", commodity: "", rate: { commodity: "EUR", quantity: "3" } },
    { date: "2026-01-08", commodity: "USD", rate: { commodity: "", quantity: "3" } },
    { date: "2026-01-19", commodity: "USD", rate: { commodity: "EUR", quantity: "-3" } },
    { date: "2026-01-01", commodity: "USD", rate: { commodity: "€", quantity: "0.123456789012345678901234" } },
    { date: "2026-01-07", commodity: "AAA", rate: { commodity: ",", quantity: "5" } },
  ]);
  expect(() => decodePrices("not a row")).toThrow("not a P row");
});

test("diffPrices compares the rate text exactly, in order, and checks that the file is ours and the line holds a P", () => {
  const theirs = decodePrices("P 2026-01-01 USD 0.80 EUR\nP 2026-01-02 USD 7 EUR\n");
  const texts = ["P 2026-01-01 USD 0.80 EUR\n\nP 2026-01-02 USD 7 EUR\n"];
  const mine = (over: Record<string, unknown> = {}) => [
    { date: "2026-01-01", commodity: "USD", rate: { commodity: "EUR", quantity: "0.80" }, file: "/w/a.journal", line: 1 },
    { date: "2026-01-02", commodity: "USD", rate: { commodity: "EUR", quantity: "7" }, file: "/w/a.journal", line: 3, ...over },
  ];
  expect(diffPrices(theirs, mine(), ["/w/a.journal"], texts)).toBeNull();
  expect(diffPrices(theirs, [{ ...mine()[0], rate: { commodity: "EUR", quantity: "0.8" } } as never, mine()[1] as never], ["/w/a.journal"], texts)).toBe(
    '[0].rate.quantity: hledger="0.80" ours="0.8"',
  );
  expect(diffPrices(theirs, mine({ commodity: "GBP" }) as never, ["/w/a.journal"], texts)).toContain("[1].commodity");
  expect(diffPrices(theirs, mine({ line: 2 }) as never, ["/w/a.journal"], texts)).toBe("[1].line: line 2 of a.journal is not a P line");
  expect(diffPrices(theirs, mine({ file: "/w/zzz" }) as never, ["/w/a.journal"], texts)).toBe("[1].file: /w/zzz is none of the files given");
  expect(diffPrices(theirs, mine().slice(0, 1) as never, ["/w/a.journal"], texts)).toBe("length hledger=2 ours=1");
});

test("compareAll lists postings and prices on probes, and leaves them out of a case that is not compared", async () => {
  for (const name of ["post-basic", "post-elided", "post-elided-places", "post-virtual-nested", "post-default-commodity", "prices-order-a", "prices-rate-forms", "prices-names"]) {
    const c = await compareAll([probe(name)]);
    expect([name, c.raw.status, c.postings, c.prices]).toEqual([name, "PASS", pass, pass]);
  }
  const pair = await compareAll([probe("post-files-b"), probe("post-files-a"), probe("post-files-b")]);
  expect([pair.postings, pair.prices]).toEqual([pass, pass]);
  // ledgermill refuses a rate with a price: SKIP, and nothing else is asked
  const refused = await compareAll([join(import.meta.dir, "../spec/hledger/probes/refused/prices-rate-annotations.journal")]);
  expect(refused.raw.status).toBe("SKIP");
  expect([refused.postings, refused.prices]).toEqual([null, null]);
}, 60_000);

// ───────────── holdings ─────────────
const balanceJson = (rows: [string, [string, string, number][]][]) =>
  JSON.stringify([
    rows.map(([account, amounts]) => [
      account,
      account,
      0,
      amounts.map(([acommodity, mantissa, places]) => ({
        acommodity,
        acost: null,
        aquantity: { decimalMantissa: mantissa, decimalPlaces: places, floatingPoint: 0 },
      })),
    ]),
    [],
  ]).replace(/"decimalMantissa":"(-?\d+)"/g, '"decimalMantissa":$1');

test("decimalSum adds exactly, by value: no trailing zeros, no negative zero", () => {
  const d = (m: bigint, p: number) => ({ m, p });
  expect(decimalSum([d(1250n, 2), d(5n, 1)])).toBe("13");
  expect(decimalSum([d(-5n, 1), d(5n, 1)])).toBe("0");
  expect(decimalSum([d(-1n, 10)])).toBe("-0.0000000001");
  expect(decimalSum([d(100n, 0)])).toBe("100");
  expect(decimalSum([])).toBe("0");
});

test("decodeBalance adds the amounts of a commodity whatever their costs, drops zero sums and reads a big mantissa", () => {
  const json = balanceJson([
    ["a", [["X", "5", 0], ["X", "10", 0], ["EUR", "-250", 2]]],
    ["b", [["X", "0", 0], ["Y", "100000000000000000001", 1]]],
    ["c", [["X", "5", 0], ["X", "-5", 0]]],
  ]);
  const rows = decodeBalance(json);
  expect([...rows.keys()]).toEqual(["a", "b"]);
  expect(rows.get("a")).toEqual(new Map([["X", "15"], ["EUR", "-2.5"]]));
  expect(rows.get("b")).toEqual(new Map([["Y", "10000000000000000000.1"]]));
  expect([...decodeBalance("[[],[]]").keys()]).toEqual([]);
});

test("currencyQuery anchors the pattern and escapes what a regex would read", () => {
  expect(currencyQuery("EUR")).toBe("cur:^EUR$");
  expect(currencyQuery("A+B")).toBe("cur:^A\\+B$");
  expect(currencyQuery("$")).toBe("cur:^\\$$");
  expect(currencyQuery("A.B|(C)")).toBe("cur:^A\\.B\\|\\(C\\)$");
  expect(currencyQuery("")).toBe("cur:^$");
});

test("diffHoldingRows compares units and the three lists by value, and a missing row is a zero one", () => {
  const holding = (over: Record<string, unknown> = {}) => ({
    account: "a",
    commodity: "X",
    units: "10.0",
    cost: [{ commodity: "EUR", quantity: "20.00" }],
    value: [{ commodity: "EUR", quantity: "30" }],
    cost_value: [{ commodity: "EUR", quantity: "30" }],
    ...over,
  });
  const theirs = oursAsRows([holding()]);
  expect(diffHoldingRows(theirs, oursAsRows([holding({ units: "10" })]))).toBeNull();
  expect(diffHoldingRows(theirs, oursAsRows([holding({ units: "11" })]))).toBe("a [X] units: hledger=10 ours=11");
  expect(diffHoldingRows(theirs, oursAsRows([holding({ cost: [] })]))).toBe("a [X] cost: hledger=EUR 20 ours=-");
  expect(diffHoldingRows(theirs, oursAsRows([holding({ value: [{ commodity: "USD", quantity: "30" }] })]))).toBe(
    "a [X] value: hledger=EUR 30 ours=USD 30",
  );
  expect(diffHoldingRows(theirs, oursAsRows([]))).toBe("a [X] units: hledger=10 ours=0");
  // exact zeros are the reference's missing rows; a zero that only rounds is a quantity, and the quantity is zero
  const zero = holding({ units: "0", cost: [], value: [{ commodity: "EUR", quantity: "0.0000000000" }], cost_value: [] });
  expect(diffHoldingRows(new Map(), oursAsRows([zero]))).toBeNull();
});

test("holdingsInOrder wants account names by segment and commodities by code point", () => {
  const h = (account: string, commodity: string) => ({ account, commodity, units: "1", cost: [], value: [], cost_value: [] });
  expect(holdingsInOrder([h("a:b", "X"), h("a b", ""), h("a-b", "X"), h("Émile", "X"), h("é", "X")])).toBeNull();
  expect(holdingsInOrder([h("a b", "X"), h("a:b", "X")])).toContain("a b [X] comes before a:b [X]");
  expect(holdingsInOrder([h("a", "x"), h("a", "X")])).toContain("a [x] comes before a [X]");
  expect(holdingsInOrder([h("a", "$"), h("a", "")])).toContain("comes before");
  expect(holdingsInOrder([h("a", ""), h("a", "$"), h("a", "€")])).toBeNull();
});

test("holdingQuestions asks no end and three ends around the P lines in EUR, USD and the first commodity priced", () => {
  const questions = holdingQuestions(["P 2026-01-05 X 2 GBP\nP 2026-01-09 Y 3 EUR\n"]);
  expect([...new Set(questions.map((q) => q.end))]).toEqual([null, "2026-01-04", "2026-01-09", "2026-02-08"]);
  expect([...new Set(questions.map((q) => q.commodity))]).toEqual(["EUR", "USD", "X"]);
  expect(questions).toHaveLength(12);
});

test("holdingQuestions without a P line asks no end and the day after the middle transaction, in EUR", () => {
  const text = "2026-01-05 a\n    x  1\n    y\n\n2026-02-10 b\n    x  1\n    y\n\n2026-02-28 c\n    x  1\n    y\n";
  expect(holdingQuestions([text])).toEqual([
    { end: null, commodity: "EUR" },
    { end: "2026-02-11", commodity: "EUR" },
  ]);
  expect(holdingQuestions(["; nothing"])).toEqual([{ end: null, commodity: "EUR" }]);
});

test("localToday is the local date, padded", () => {
  expect(localToday(new Date(2026, 0, 5, 23, 59))).toBe("2026-01-05");
  expect(localToday(new Date(2026, 11, 31, 0, 0))).toBe("2026-12-31");
});

test("compareHoldings passes on probes, skips what a cur: pattern cannot tell apart, and refuses with a SKIP", async () => {
  const run = (name: string, end: string | null, commodity: string) => compareHoldings([probe(name)], { end, commodity }, new Map());
  expect(await run("hold-cost", null, "EUR")).toEqual(pass);
  expect(await run("hold-cost", null, "X")).toEqual(pass);
  expect(await run("hold-e-tags", "2026-03-02", "EUR")).toEqual(pass);
  expect(await run("hold-tidy-zero", null, "EUR")).toEqual(pass);
  expect((await run("hold-cur-regex", null, "EUR")).status).toBe("SKIP");
  expect(await run("conversion-several", null, "EUR")).toEqual({ status: "SKIP", note: "unsupported: cost-conversion-postings" });
}, 60_000);

test("comparePlainledger reproduces Plainledger's reads and reports a virtual posting on a tracked account as a change", async () => {
  const app = (name: string) => join(import.meta.dir, "journals/app", `${name}.journal`);
  expect(await comparePlainledger([app("proj002-price-total")], new Map())).toEqual({ verdict: pass, changes: null });
  // (assets:bank) is ignored by holdings(): Plainledger's per-commodity runs, with no --real, add its 5 X
  const dir = mkdtempSync(join(tmpdir(), "holdings-"));
  const journal = join(dir, "virtual.journal");
  writeFileSync(journal, "P 2026-01-01 X 2 EUR\n\n2026-01-05 t\n    assets:bank  10 X\n    equity\n    (assets:bank)  5 X\n");
  const virtual = await comparePlainledger([journal], new Map());
  expect(virtual.verdict).toEqual(pass);
  expect(virtual.changes).toBe("assets:bank [X] marketValue: Plainledger=30 ours=20");
}, 60_000);

// ───────────── Beancount: prices, cost, value, holdings ─────────────
const sep = "\0";

test("decodeCell reads the amounts of a holdings cell, sorted by commodity, and nothing else", () => {
  expect(decodeCell("()")).toEqual([]);
  expect(decodeCell("(-0.5 EUR)")).toEqual([`EUR${sep}-0.5`]);
  expect(decodeCell("(35 USD,20 EUR,3 CHF,2 MMM)")).toEqual([`CHF${sep}3`, `EUR${sep}20`, `MMM${sep}2`, `USD${sep}35`]);
  expect(decodeCell(" (0.9999999999999999999999999999 EUR) ")).toEqual([`EUR${sep}0.9999999999999999999999999999`]);
  expect(() => decodeCell("10 EUR")).toThrow("not a cell");
  expect(() => decodeCell("(10)")).toThrow("not an amount");
});

test("oursAsExactRows keeps the places as given and leaves out a holding with nothing in it", () => {
  const q = (commodity: string, quantity: string) => ({ commodity, quantity });
  const rows = oursAsExactRows([
    { account: "Assets:A", commodity: "X", units: "10.50", cost: [q("EUR", "21.00")], value: [], cost_value: [q("EUR", "21.00")] },
    { account: "Assets:B", commodity: "X", units: "0", cost: [], value: [], cost_value: [] },
  ]);
  expect([...rows.keys()]).toEqual([`Assets:A${sep}X`]);
  expect(rows.get(`Assets:A${sep}X`)).toEqual({ units: "10.50", cost: [`EUR${sep}21.00`], value: [], costValue: [`EUR${sep}21.00`] });
  // places are part of the comparison: 21.0 is not 21.00
  const theirs = new Map([[`Assets:A${sep}X`, { units: "10.50", cost: [`EUR${sep}21.0`], value: [], costValue: [`EUR${sep}21.00`] }]]);
  expect(diffHoldingRows(theirs, rows, "bean-query")).toBe("Assets:A [X] cost: bean-query=EUR 21.0 ours=EUR 21.00");
  expect(diffHoldingRows(rows, rows, "bean-query")).toBeNull();
});

test("beanValueQueries asks around the price dates of the table and, with none, at a transaction", () => {
  const tx = (date: string) => ({ date }) as never;
  expect(beanValueQueries(["2026-07-31", "2026-08-01", "2026-07-31"], { from: "USD", to: "EUR" }, []).map((q) => `${q.date} ${q.commodity}`)).toEqual(
    ["2026-07-30", "2026-07-31", "2026-08-01", "2026-08-31"].flatMap((d) => ["EUR", "USD"].map((c) => `${d} ${c}`)),
  );
  expect(beanValueQueries(["2026-01-01"], { from: "BTC", to: "CHF" }, []).filter((q) => q.date === "2026-01-01").map((q) => q.commodity)).toEqual(["EUR", "USD", "CHF", "BTC"]);
  expect(beanValueQueries([], null, [tx("2026-01-01"), tx("2026-01-02"), tx("2026-01-03")])).toEqual([
    { date: "2026-01-02", commodity: "EUR" },
    { date: "2026-01-02", commodity: "USD" },
  ]);
  expect(beanValueQueries([], null, [])).toEqual([]);
});

test("beanHoldingQuestions asks with no date and at the first, middle and last value date", () => {
  const values = ["2026-07-30", "2026-07-31", "2026-08-01"].flatMap((date) => ["EUR", "USD"].map((commodity) => ({ date, commodity })));
  expect(beanHoldingQuestions(values).map((q) => `${q.through ?? "-"} ${q.commodity}`)).toEqual(
    ["-", "2026-07-30", "2026-07-31", "2026-08-01"].flatMap((d) => ["EUR", "USD"].map((c) => `${d} ${c}`)),
  );
  expect(beanHoldingQuestions([])).toEqual([{ through: null, commodity: "EUR" }]);
});

test("tally adds a Beancount case to its own counts", () => {
  const t = tallies();
  const c: Comparison = {
    raw: pass,
    cost: pass,
    values: [{ query: { date: "2026-01-01", commodity: "EUR" }, verdict: { status: "SKIP", note: "unsupported: price-both-ways" } }],
    postings: null,
    prices: pass,
    holdings: [],
    plainledger: null,
    beanHoldings: [{ question: { through: null, commodity: "EUR" }, verdict: { status: "FAIL", note: "x" } }],
    format: "beancount",
  };
  tally(c, t);
  expect(t.beancount).toEqual({
    cost: { PASS: 1, FAIL: 0, SKIP: 0, why: {} },
    value: { PASS: 0, FAIL: 0, SKIP: 1, why: { "price-both-ways": 1 } },
    prices: { PASS: 1, FAIL: 0, SKIP: 0, why: {} },
    holdings: { PASS: 0, FAIL: 1, SKIP: 0, why: {} },
  });
  expect(t.cost).toEqual(counts());
  expect(summarize(c)).toEqual({ status: "FAIL", note: "holdings through=- in EUR: x" });
});

test("SKIPs are counted by what was refused, and a refusal not expected is reported", () => {
  expect(skipReason("unsupported: price-both-ways")).toBe("price-both-ways");
  expect(skipReason("unsupported: include (hledger fails)")).toBe("include");
  expect(skipReason("unsupported-syntax price-both-ways")).toBe("price-both-ways");
  expect(skipReason("ignored: document (we do not look at files): x")).toBe("document");
  expect(skipReason("cur: cannot tell X from another commodity")).toBe("cur");
  expect(skipReason("value=2026-01-01,CHF: unsupported: price-both-ways")).toBe("price-both-ways");
  expect(skipReason("holdings through=- in EUR: unsupported: price-both-ways")).toBe("price-both-ways");
  const t = counts();
  t.SKIP = 3;
  t.why = { "price-both-ways": 2, include: 1 };
  // `include` stands for any refusal not in EXPECTED_SKIPS.
  expect(countsLine(t)).toBe("0 pass, 0 fail, 3 skip (include 1, price-both-ways 2)");
  expect(countsLine(counts())).toBe("0 pass, 0 fail, 0 skip");
  expect(unexpectedSkips(t)).toEqual({ include: 1 });
});

// These run bean-query (on PATH, like the rest of the harness) on probes of the spec.
const beanProbe = (name: string) => join(import.meta.dir, "../spec/beancount/probes", `${name}.beancount`);
test("the Beancount reads pass on the probes of their notes", async () => {
  for (const name of ["price-table", "convert-rate-dates", "convert-cost-bridge", "cost-of-position", "holdings-sums"]) {
    const c = await compareAll([beanProbe(name)]);
    expect([name, c.raw.status, c.prices?.status, c.cost?.status]).toEqual([name, "PASS", "PASS", "PASS"]);
    expect(c.values.every((v) => v.verdict.status === "PASS")).toBe(true);
    expect((c.beanHoldings ?? []).every((v) => v.verdict.status === "PASS")).toBe(true);
    expect((c.beanHoldings ?? []).length).toBeGreaterThan(0);
  }
}, 120_000);

test("a Beancount journal we refuse is a SKIP, and is not asked the reads", async () => {
  const c = await compareAll([join(import.meta.dir, "../spec/beancount/probes/refused/number-expression-stacked-sign.beancount")]);
  expect(c.raw.status).toBe("SKIP");
  expect([c.prices, c.cost, c.values, c.beanHoldings]).toEqual([null, null, [], undefined]);
}, 60_000);

test("the Beancount read comparisons can be called alone", async () => {
  const path = beanProbe("convert-rate-dates");
  const booked = (await compareAll([path])).raw;
  expect(booked.status).toBe("PASS");
  expect((await compareBeanValue(path, [], { date: "2026-02-03", commodity: "EUR" })).status).toBe("FAIL");
  expect((await compareBeanHoldings(path, { through: "2026-01-09", commodity: "EUR" })).status).toBe("PASS");
  expect((await compareBeanPrices(path, [])).note).toContain("length bean-query=");
  expect((await compareBeanCost(path, [])).status).toBe("FAIL");
}, 60_000);

test("sameWithoutWhitespace ignores every kind of blank and nothing else", () => {
  expect(sameWithoutWhitespace("a  b\t1\r\n", " a b 1")).toBe(true);
  expect(sameWithoutWhitespace("a b", "ab ")).toBe(true);
  expect(sameWithoutWhitespace("a b", "a c")).toBe(false);
  expect(sameWithoutWhitespace("1,5", "1.5")).toBe(false);
});

test("compareFormat passes a journal it realigns, one it leaves alone and one hledger rejects", async () => {
  const dir = mkdtempSync(join(tmpdir(), "ledgermill-test-"));
  const write = (name: string, text: string) => {
    const path = join(dir, name);
    writeFileSync(path, text);
    return path;
  };
  const misaligned = await compareFormat([write("a.journal", "2026-01-01 t\n  expenses:food  1.50 EUR\n  assets:cash:bank   -1.50 EUR\n")]);
  expect(misaligned).toEqual({ verdict: pass, changed: true });
  const aligned = await compareFormat([write("b.journal", "2026-01-01 t\n    a   1 EUR\n    b  -1 EUR\n")]);
  expect(aligned).toEqual({ verdict: pass, changed: false });
  const rejected = await compareFormat([write("c.journal", "2026-01-01 t\n  a   1 EUR\n  b  -2 EUR\n")]);
  expect(rejected.verdict).toEqual(pass);
  mkdirSync(join(dir, "again"));
  const pair = await compareFormat([write("d.journal", "2026-01-01 t\n  a   1 EUR\n  b\n"), write("again/d.journal", "2026-01-02 t\n  a   1 EUR\n  b\n")]);
  expect(pair.verdict).toEqual(pass);
}, 60_000);

test("likeBeanFormat gives the shape bean-format prints: LF endings and a final newline", () => {
  expect(likeBeanFormat("a\r\nb\rc")).toBe("a\nb\nc\n");
  expect(likeBeanFormat("a\n")).toBe("a\n");
  expect(likeBeanFormat("")).toBe("");
});

test("hasMultilineString finds a string over a line break, not a comment's quote or an escaped one", () => {
  expect(hasMultilineString('2026-01-01 * "a\n  Assets:Bank  5 EUR"\n')).toBe(true);
  expect(hasMultilineString('2026-01-01 * "payee" "narration"\n  A:B  1 EUR\n')).toBe(false);
  expect(hasMultilineString('; a " in a comment\n2026-01-01 * "x"\n')).toBe(false);
  expect(hasMultilineString('2026-01-01 * "x" ; "\n  A:B  1 EUR\n')).toBe(false);
  expect(hasMultilineString('2026-01-01 * "a \\" b"\n')).toBe(false);
  expect(hasMultilineString('2026-01-01 * "a ; not a comment\nb"\n')).toBe(true);
});

test("hasOneIndent looks at the account lines only", () => {
  expect(hasOneIndent("2026-01-01 *\n  Expenses:Food  1 EUR\n  Assets:Bank\n      note: 1\n    ; c\n")).toBe(true);
  expect(hasOneIndent("2026-01-01 *\n  Expenses:Food  1 EUR\n    Assets:Bank\n")).toBe(false);
  expect(hasOneIndent("2026-01-01 *\n\tExpenses:Food  1 EUR\n Assets:Bank\n")).toBe(true);
  expect(hasOneIndent("2026-01-01 *\n")).toBe(true);
});

test("designDifference names why alignment alone does not decide, or null", () => {
  const plain = "2026-01-01 *\n  A:B  1 EUR\n  C:D\n";
  expect(designDifference(plain, true)).toBeNull();
  expect(designDifference(plain, false)).toContain("unchanged");
  expect(designDifference('2026-01-01 * "a\nb"\n', true)).toBe("multi-line string");
  expect(designDifference("2026-01-01 *\n  A:B  1 EUR\n    C:D\n", true)).toBe("several indents");
});

test("compareFormat on Beancount: aligned like bean-format, by design, and a file it refuses", async () => {
  const dir = mkdtempSync(join(tmpdir(), "ledgermill-test-"));
  const write = (name: string, text: string) => {
    const path = join(dir, name);
    writeFileSync(path, text);
    return path;
  };
  const entry = "2026-01-01 * \"t\"\n  Expenses:Food  1.50 EUR\n  Assets:Cash:Bank   -1.50 EUR\n";
  expect(await compareFormat([write("a.beancount", entry)])).toEqual({ verdict: pass, changed: true, reference: "equal" });
  expect(await compareFormat([write("b.beancount", entry.replace(/\n/g, "\r\n"))])).toEqual({ verdict: pass, changed: true, reference: "equal" });
  const aligned = (await compareFormat([write("c.beancount", "2026-01-01 * \"t\"\n  Assets:A  -1 EUR\n  Assets:B   1 EUR\n")]));
  expect(aligned).toEqual({ verdict: pass, changed: false, reference: "equal" });
  const indents = await compareFormat([write("d.beancount", `${entry}\n2026-01-02 * "u"\n    Expenses:Food  1.50 EUR\n    Assets:Cash:Bank   -1.50 EUR\n    Assets:X\n  Assets:Y 0 EUR\n`)]);
  expect(indents.verdict).toEqual(pass);
  const refused = await compareFormat([write("e.beancount", "2026-01-01 * \"t\"\n  Expenses:Food  --3 EUR\n  Assets:Bank  -3   EUR\n")]);
  expect(refused).toEqual({ verdict: pass, changed: false, reference: expect.any(String) });
}, 60_000);

test("tally counts a Beancount format check apart from the hledger one, and beanFormatLine says how", () => {
  const t = tallies();
  const base = { raw: pass, cost: null, values: [], postings: null, prices: null, holdings: [], plainledger: null };
  tally({ ...base, formatCheck: { verdict: pass, changed: true, reference: "equal" } }, t);
  tally({ ...base, formatCheck: { verdict: pass, changed: false, reference: "design" } }, t);
  tally({ ...base, formatCheck: { verdict: { status: "FAIL", note: "x" }, changed: true, reference: "none" } }, t);
  tally({ ...base, formatCheck: { verdict: pass, changed: true } }, t);
  expect(beanFormatLine(t)).toBe("2 pass, 1 fail (2 changed, 1 returned unchanged; bean-format: 1 equal, 1 differ by design, 1 no reference)");
  expect(t.format).toEqual({ PASS: 1, FAIL: 0, SKIP: 0, why: {} });
});

// ───────────── several ledgers ─────────────
/** A `COMMODITY\0QUANTITY` line, or an `ACCOUNT\0COMMODITY` key. */
const n = (a: string, b: string): string => `${a}\0${b}`;

test("ledgersOf makes a ledger of all the Beancount files and one of all the hledger files, in the order of their first file", () => {
  expect(ledgersOf(["/x/a.beancount", "/x/h1.journal", "/x/b.bean", "/x/h2.journal"])).toEqual([
    { format: "beancount", paths: ["/x/a.beancount", "/x/b.bean"] },
    { format: "hledger", paths: ["/x/h1.journal", "/x/h2.journal"] },
  ]);
  expect(ledgersOf(["/x/h1.journal", "/x/a.beancount"]).map((l) => l.format)).toEqual(["hledger", "beancount"]);
  expect(isMultiLedger(["/x/h1.journal", "/x/h2.journal"])).toBe(false);
  expect(isMultiLedger(["/x/a.beancount"])).toBe(false);
  expect(isMultiLedger(["/x/h1.journal", "/x/a.beancount"])).toBe(true);
  expect(isMultiLedger(["/x/a.beancount", "/y/a.beancount"])).toBe(true);
});

test("beancountRoot is the first file followed by an include of each other file, in order; one file is its own root", () => {
  expect(beancountRoot(["/x/a.beancount"])).toEqual({ root: "/x/a.beancount", dir: null });
  const [a, b, c] = ["a.beancount", "b.beancount", "empty.beancount"].map((f) => join(SEVERAL, f)) as [string, string, string];
  const { root, dir } = beancountRoot([a, b, c]);
  try {
    expect(dir).not.toBeNull();
    expect(basename(root)).toBe("a.beancount");
    const lines = readFileSync(root, "utf8").split("\n");
    expect(lines.slice(-3)).toEqual([`include "${b}"`, `include "${c}"`, ""]);
    expect(readFileSync(root, "utf8").startsWith(readFileSync(a, "utf8"))).toBe(true);
  } finally {
    if (dir) rmSync(dir, { recursive: true });
  }
});

test("inSetOrder puts a ledger's rows by date and the position of the file, keeping the order of one file", () => {
  const rows = [{ d: "2", f: 1, n: 0 }, { d: "1", f: 1, n: 1 }, { d: "1", f: 0, n: 2 }, { d: "1", f: 0, n: 3 }];
  expect(inSetOrder(rows, (r) => ({ date: r.d, file: r.f })).map((r) => r.n)).toEqual([2, 3, 1, 0]);
});

test("alignTo puts ours in the order of the reference's keys, matching equal keys in turn, and refuses other lists", () => {
  const ours = ["b1", "a", "b2"];
  const key = (s: string) => s.replace(/\d/, "");
  expect(alignTo(ours, key, ["b", "a", "b"])).toEqual(["b1", "a", "b2"]);
  expect(alignTo(ours, key, ["a", "b", "b"])).toEqual(["a", "b1", "b2"]);
  expect(alignTo(ours, key, ["a", "b"])).toBeNull();
  expect(alignTo(ours, key, ["a", "b", "b", "b"])).toBeNull();
  expect(alignTo(ours, key, ["a", "a", "b"])).toBeNull();
});

test("manifestIndex is the first path equal to the file, else the first with its basename", () => {
  const paths = ["/x/a.beancount", "/x/h.journal", "/y/a.beancount"];
  expect(manifestIndex("/y/a.beancount", paths)).toBe(2);
  expect(manifestIndex("other/h.journal", paths)).toBe(1);
  expect(manifestIndex("a.beancount", paths)).toBe(0);
  expect(manifestIndex("/x/nothing.journal", paths)).toBe(-1);
});

test("mergeOrder sorts by date, then by the position of the file, and keeps each ledger's own order otherwise", () => {
  const first = [{ date: "2026-01-05", file: 0 }, { date: "2026-01-05", file: 0 }, { date: "2026-01-10", file: 0 }];
  const second = [{ date: "2026-01-03", file: 1 }, { date: "2026-01-05", file: 1 }];
  expect(mergeOrder([first, second])).toEqual([
    { ledger: 1, index: 0 },
    { ledger: 0, index: 0 },
    { ledger: 0, index: 1 },
    { ledger: 1, index: 1 },
    { ledger: 0, index: 2 },
  ]);
  // The same files the other way round in the manifest: the shared day swaps.
  const swapped = [first.map((k) => ({ ...k, file: 1 })), second.map((k) => ({ ...k, file: 0 }))];
  expect(mergeOrder(swapped)).toEqual([
    { ledger: 1, index: 0 },
    { ledger: 1, index: 1 },
    { ledger: 0, index: 0 },
    { ledger: 0, index: 1 },
    { ledger: 0, index: 2 },
  ]);
  // Two ledgers with a file in common: the earlier ledger first.
  expect(mergeOrder([[{ date: "d", file: 2 }], [{ date: "d", file: 2 }]])).toEqual([
    { ledger: 0, index: 0 },
    { ledger: 1, index: 0 },
  ]);
  expect(mergeOrder([[], []])).toEqual([]);
});

test("mergeLists and splitLists are each other's inverse, and splitLists refuses a list of another length", () => {
  const order = [{ ledger: 1, index: 0 }, { ledger: 0, index: 0 }, { ledger: 1, index: 1 }];
  expect(mergeLists([["a"], ["x", "y"]], order)).toEqual(["x", "a", "y"]);
  expect(splitLists(["x", "a", "y"], order, 3)).toEqual([["a"], ["x", "y"], []]);
  expect(splitLists(["x", "a"], order, 2)).toBeNull();
});

test("expectedFirstError takes the rejection whose file comes first in the manifest, the earlier ledger on a tie", () => {
  const paths = ["/x/a.beancount", "/x/h.journal", "/x/b.beancount"];
  // Both Beancount files are one ledger: a rejection of it is ranked by the file its error is in.
  const ledgers = ledgersOf(paths);
  const at = (ledger: number, file: string, line: number) => ({ ledger, format: (ledgers[ledger] as { format: "hledger" | "beancount" }).format, message: `m${ledger}`, first: { file, line } });
  expect(expectedFirstError([], paths, ledgers)).toBeNull();
  expect(expectedFirstError([at(0, "b.beancount", 1), at(1, "h.journal", 9)], paths, ledgers)).toEqual(at(1, "h.journal", 9));
  expect(expectedFirstError([at(1, "h.journal", 9), at(0, "a.beancount", 20)], paths, ledgers)).toEqual(at(0, "a.beancount", 20));
  // An error in a file of the hledger ledger that is not its first: the rank is the file's.
  const two = ["/x/h1.journal", "/x/a.beancount", "/x/h2.journal"];
  const both = ledgersOf(two);
  const h2 = { ledger: 0, format: "hledger" as const, message: "h", first: { file: "h2.journal", line: 3 } };
  const bean = { ledger: 1, format: "beancount" as const, message: "b", first: { file: "a.beancount", line: 1 } };
  expect(expectedFirstError([h2, bean], two, both)).toEqual(bean);
  // A file the manifest lacks counts as its ledger's first file; on a tie the earlier ledger.
  const lost = { ledger: 1, format: "beancount" as const, message: "l", first: { file: "elsewhere.beancount", line: 1 } };
  expect(expectedFirstError([lost, h2], two, both)).toEqual(lost);
  expect(expectedFirstError([{ ...lost, ledger: 0 }, { ...bean, first: { file: "h1.journal", line: 2 } }], two, both)).toEqual({ ...lost, ledger: 0 });
  // No position and another rejection: only "both fail" can be asked.
  const unplaced = { ledger: 0, format: "hledger" as const, message: "u", first: null };
  expect(expectedFirstError([bean, unplaced], two, both)).toEqual(unplaced);
  expect(expectedFirstError([unplaced], two, both)).toEqual(unplaced);
});

const hrow = (units: string, cost: string[] = [], value: string[] = [], costValue: string[] = []) => ({ units, cost, value, costValue });

test("sumHoldingRows adds rows of one account and commodity exactly and passes the others on", () => {
  const first = new Map([
    [n("Assets:Stock", "STOCK"), hrow("2.50", [n("EUR", "20.00")], [n("EUR", "22")], [n("EUR", "20.00")])],
    [n("Assets:Bank", "EUR"), hrow("-20", [n("EUR", "-20")])],
  ]);
  const second = new Map([
    [n("Assets:Stock", "STOCK"), hrow("0.5", [n("EUR", "-5.5"), n("USD", "1")], [n("EUR", "-2")])],
    [n("Expenses:Food", "EUR"), hrow("3.0")],
  ]);
  const { rows, summed } = sumHoldingRows([first, second]);
  expect([...summed]).toEqual([n("Assets:Stock", "STOCK")]);
  expect(rows.get(n("Assets:Stock", "STOCK"))).toEqual(hrow("3", [n("EUR", "14.5"), n("USD", "1")], [n("EUR", "20")], [n("EUR", "20")]));
  expect(rows.get(n("Assets:Bank", "EUR"))).toEqual(hrow("-20", [n("EUR", "-20")]));
  expect(rows.get(n("Expenses:Food", "EUR"))).toEqual(hrow("3.0"));
});

test("sumHoldingRows leaves a zero sum out of a list, writes a units sum of zero as 0 and drops a row with nothing left", () => {
  const key = n("Assets:A", "X");
  const { rows, summed } = sumHoldingRows([
    new Map([[key, hrow("1.5", [n("EUR", "3.00")], [n("EUR", "1E-7")])]]),
    new Map([[key, hrow("-1.50", [n("EUR", "-3")], [n("EUR", "-0.0000001")], [n("USD", "5")])]]),
  ]);
  expect(summed.has(key)).toBe(true);
  expect(rows.get(key)).toEqual(hrow("0", [], [], [n("USD", "5")]));
  const gone = sumHoldingRows([new Map([[key, hrow("1")]]), new Map([[key, hrow("-1.0")]])]);
  expect(gone.rows.size).toBe(0);
  expect(gone.summed.has(key)).toBe(true);
});

const heldRow = (over: Record<string, unknown> = {}) => ({
  account: "a",
  commodity: "X",
  units: "3",
  cost: [{ commodity: "EUR", quantity: "14.50" }],
  value: [],
  cost_value: [],
  ...over,
});

test("summedShape finds a zero sum in a list, a zero units written otherwise and a row with nothing in it, only for summed keys", () => {
  const summed = new Set([n("a", "X")]);
  expect(summedShape([heldRow()], summed)).toBeNull();
  expect(summedShape([heldRow({ cost: [{ commodity: "EUR", quantity: "0.00" }] })], summed)).toBe("a [X] cost: a sum of zero is listed (0.00 EUR)");
  expect(summedShape([heldRow({ units: "0.0" })], summed)).toBe("a [X] units: a sum of zero is written 0.0, not 0");
  expect(summedShape([heldRow({ units: "0", cost: [] })], summed)).toBe("a [X]: a row with nothing in it is listed");
  expect(summedShape([heldRow({ units: "0", cost: [{ commodity: "USD", quantity: "1" }] })], summed)).toBeNull();
  expect(summedShape([heldRow({ units: "0.0", cost: [] })], new Set())).toBeNull();
});

test("diffSetHoldings compares exact rows exactly and the others by value", () => {
  const theirs = new Map([[n("a", "X"), hrow("3.0", [n("EUR", "14.5")])]]);
  const oursLong = [heldRow({ units: "3.00" })];
  // Not exact: places do not matter.
  expect(diffSetHoldings(theirs, oursLong, new Set())).toBeNull();
  // Exact: places do.
  expect(diffSetHoldings(theirs, oursLong, new Set([n("a", "X")]))).toBe("a [X] units: reference=3.0 ours=3.00");
  expect(diffSetHoldings(new Map([[n("a", "X"), hrow("3.00", [n("EUR", "14.50")])]]), oursLong, new Set([n("a", "X")]))).toBeNull();
  // A row of ours that the reference lacks, and a difference of value.
  expect(diffSetHoldings(new Map(), oursLong, new Set())).toBe("a [X] units: reference=0 ours=3");
  expect(diffSetHoldings(theirs, [heldRow({ units: "4" })], new Set())).toBe("a [X] units: reference=3 ours=4");
});

test("attributePrices gives each row to the first file that still has a P line of its date", () => {
  const texts = ["P 2026-01-05 X 1 EUR\nP 2026-01-07 X 2 EUR\n", "P 2026-01-05 Y 1 EUR\nP 2026-01-05 X 3 EUR\n"];
  expect(attributePrices(["2026-01-05", "2026-01-05", "2026-01-05", "2026-01-07"], texts)).toEqual([0, 1, 1, 0]);
  expect(attributePrices(["2026-01-05", "2026-01-06"], texts)).toBeNull();
  expect(attributePrices([], texts)).toEqual([]);
});

test("thinQueries keeps at most four dates, spread, times at most four commodities with EUR and USD first", () => {
  const q = (date: string, commodity: string) => ({ date, commodity });
  const few = [q("2026-01-02", "STOCK"), q("2026-01-01", "EUR")];
  expect(thinQueries(few)).toEqual([q("2026-01-01", "EUR"), q("2026-01-01", "STOCK"), q("2026-01-02", "EUR"), q("2026-01-02", "STOCK")]);
  const dates = ["2026-01-01", "2026-01-02", "2026-01-03", "2026-01-04", "2026-01-05", "2026-01-06", "2026-01-07"];
  const many = [...dates.map((d) => q(d, "C1")), q(dates[0] as string, "C2"), q(dates[0] as string, "USD"), q(dates[0] as string, "C3"), q(dates[0] as string, "C4"), q(dates[0] as string, "EUR")];
  expect(thinQueries(many).map((x) => x.date)).toEqual(
    ["2026-01-01", "2026-01-03", "2026-01-05", "2026-01-07"].flatMap((d) => [d, d, d, d]),
  );
  expect([...new Set(thinQueries(many).map((x) => x.commodity))]).toEqual(["EUR", "USD", "C1", "C2"]);
  expect(thinQueries([])).toEqual([]);
});

test("setHoldingQuestions asks for no end and the first, middle and last date, in at most three commodities", () => {
  const v = (date: string, commodity: string) => ({ date, commodity });
  expect(setHoldingQuestions([])).toEqual([{ end: null, commodity: "EUR" }]);
  expect(setHoldingQuestions([v("2026-01-02", "STOCK"), v("2026-01-04", "USD"), v("2026-01-06", "EUR")])).toEqual(
    [null, "2026-01-02", "2026-01-04", "2026-01-06"].flatMap((end) => ["EUR", "USD", "STOCK"].map((commodity) => ({ end, commodity }))),
  );
});

const SEVERAL = join(import.meta.dir, "../spec/beancount/probes/several-files");

test("compareAll compares sets of several ledgers against the reference, in any order of the manifest", async () => {
  const [a, b, c] = ["a.beancount", "b.beancount", "c.journal"].map((f) => join(SEVERAL, f)) as [string, string, string];
  for (const set of [[b, a], [c, a, b], [a, c, b]]) {
    const result = await compareAll(set, false, undefined, { holdings: true });
    expect(result.multi).toBe(true);
    expect(result.raw).toEqual(pass);
    expect([result.postings, result.prices, result.cost]).toEqual([pass, pass, pass]);
    expect(result.values.length).toBeGreaterThan(0);
    expect(result.holdings.length).toBeGreaterThan(0);
    expect(summarize(result)).toEqual(pass);
  }
}, 120_000);

test("compareAll on a set a ledger of which is rejected: the first error is that of the file first in the manifest", async () => {
  const [ub, uj, uj2, a] = ["unbalanced.beancount", "unbalanced.journal", "unbalanced-2.journal", "a.beancount"].map((f) => join(SEVERAL, f)) as [string, string, string, string];
  for (const set of [[ub, uj], [uj, ub], [ub, a], [a, uj], [uj, uj2, ub], [ub, uj, uj2]]) {
    const result = await compareAll(set);
    expect(result.raw).toEqual({ status: "PASS", note: "both fail, same first error" });
    expect(result.postings).toBeNull();
  }
});

test("compareAll skips a set with a file ledgermill refuses", async () => {
  const result = await compareAll([join(SEVERAL, "refused.beancount"), join(SEVERAL, "a.beancount")]);
  expect(result.raw).toEqual({ status: "SKIP", note: "unsupported: plugin" });
  expect(skipReason(result.raw.note)).toBe("plugin");
});

test("tally counts a set of several ledgers apart", () => {
  const t = tallies();
  const fail = { status: "FAIL", note: "x" } as const;
  tally({ raw: pass, cost: pass, values: [{ query: { date: "d", commodity: "EUR" }, verdict: fail }], postings: pass, prices: pass, holdings: [{ question: { end: null, commodity: "EUR" }, verdict: pass }], plainledger: null, multi: true }, t);
  expect(t.multi.cost.PASS + t.multi.postings.PASS + t.multi.prices.PASS + t.multi.holdings.PASS).toBe(4);
  expect(t.multi.value.FAIL).toBe(1);
  expect(t.cost.PASS + t.holdings.PASS + t.beancount.cost.PASS).toBe(0);
});

// ───────────── the reference tools ─────────────
describe("runBeancountTool", () => {
  const path = process.env.PATH;
  const dirs: string[] = [];
  afterEach(() => {
    process.env.PATH = path;
    for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
  });

  /** Put a `tool` that runs `script` first on PATH. What it prints is made up: no line of the real tools. */
  const stub = (tool: string, script: string) => {
    const dir = mkdtempSync(join(tmpdir(), "ledgermill-stub-"));
    dirs.push(dir);
    writeFileSync(join(dir, tool), `#!/bin/sh\n${script}\n`);
    chmodSync(join(dir, tool), 0o755);
    process.env.PATH = `${dir}:${path}`;
  };
  /** Leave on PATH only what run-ref.sh itself needs, so that no installed Beancount is found; returns the directory. */
  const noBeancount = () => {
    const dir = mkdtempSync(join(tmpdir(), "ledgermill-stub-"));
    dirs.push(dir);
    for (const name of ["sh", "awk", "sed", "mktemp", "cat", "rm"]) symlinkSync(Bun.which(name) as string, join(dir, name));
    process.env.PATH = dir;
    return dir;
  };
  const traceback = (error: string) =>
    ["Traceback (most recent call last):", '  File "/made/up/pelican.py", line 3, in juggle', "    juggle(the_teapot)", error].join("\n");

  test("no frame of a traceback comes back, on either stream", async () => {
    stub("bean-check", `cat <<'END'\nbefore\n${traceback("ValueError: on stdout")}\nEND\ncat >&2 <<'END'\n${traceback("KeyError: on stderr")}\nEND\nexit 3`);
    const { stdout, stderr, exitCode } = await runBeancountTool("bean-check", []);
    expect(exitCode).toBe(3);
    expect(stdout).toBe("before\nValueError: on stdout\n");
    expect(stderr).toStartWith("KeyError: on stderr\n");
    expect(stdout + stderr).not.toMatch(/pelican|juggle|Traceback/);
  });

  test("a traceback with CRLF line endings or blanks after its header is stripped too", async () => {
    for (const end of ["\r", "  "]) {
      const lines = traceback("ValueError: teapot is empty").replace("last):", `last):${end}`);
      for (const text of [lines, `made-up.beancount:1: ${lines}`]) {
        stub("bean-check", `cat >&2 <<'END'\n${end === "\r" ? text.replace(/\r?\n/g, "\r\n") : text}\nEND`);
        const { stdout, stderr } = await runBeancountTool("bean-check", []);
        expect(stdout + stderr).not.toMatch(/pelican|juggle|Traceback/);
        expect(stderr).toContain("ValueError: teapot is empty");
        expect(stderr).toContain("[run-ref.sh: Python source lines stripped");
      }
    }
  });

  // compareFormat matches bean-format's text exactly, so the wrapper must not add or change a byte.
  test("output with no traceback comes back byte for byte", async () => {
    stub("bean-format", "printf 'a\\r\\nb \\tno newline'; printf 'also none' >&2");
    expect(await runBeancountTool("bean-format", [])).toEqual({ stdout: "a\r\nb \tno newline", stderr: "also none", exitCode: 0 });
  });

  // macOS awk gives up on such bytes in a UTF-8 locale, which lost the output and the tool's status.
  test("invalid UTF-8 in the output keeps the tool's status and the text around it", async () => {
    const locale = process.env.LC_ALL;
    process.env.LC_ALL = "en_US.UTF-8";
    try {
      stub("bean-check", "printf 'before \\351\\377 after\\n'; printf 'err \\351 end\\n' >&2; exit 1");
      expect(await runBeancountTool("bean-check", [])).toEqual({ stdout: "before \uFFFD\uFFFD after\n", stderr: "err \uFFFD end\n", exitCode: 1 });
    } finally {
      if (locale === undefined) delete process.env.LC_ALL;
      else process.env.LC_ALL = locale;
    }
  });

  // compareFormat tells two rejections apart by their first line: a PID in it would make them always differ.
  test("a tool that crashes gives its status, with no word from the shell", async () => {
    stub("bean-check", "kill -SEGV $$");
    expect(await runBeancountTool("bean-check", [])).toEqual({ stdout: "", stderr: "", exitCode: 139 });
  });

  // runBeanCheck reads a non-zero exit as "the journal is rejected", which agrees with a journal we reject too.
  test("a tool that is not on PATH throws instead of looking like a rejection", async () => {
    noBeancount();
    for (const tool of ["bean-check", "bean-query", "bean-format", "bean-python"] as const)
      await expect(runBeancountTool(tool, [])).rejects.toThrow(`cannot run ${tool} (exit 127)`);
  });

  test("a tool that is not executable throws, unless an executable one comes later on PATH", async () => {
    const dir = noBeancount();
    for (const tool of ["bean-check", "bean-query", "bean-format"]) writeFileSync(join(dir, tool), "#!/bin/sh\n");
    for (const tool of ["bean-check", "bean-query", "bean-format", "bean-python"] as const)
      await expect(runBeancountTool(tool, [])).rejects.toThrow(`cannot run ${tool} (exit 126)`);
    const later = mkdtempSync(join(tmpdir(), "ledgermill-stub-"));
    dirs.push(later);
    writeFileSync(join(later, "bean-format"), "#!/bin/sh\necho later\n", { mode: 0o755 });
    process.env.PATH = `${dir}:${later}`;
    expect((await runBeancountTool("bean-format", [])).stdout).toBe("later\n");
  });

  // bean-query can exit 0 after a traceback, and no traceback header gets past run-ref.sh to be looked for.
  test("a bean-query that exits 0 after a traceback fails the comparison, without its text", async () => {
    stub("bean-query", `cat <<'END'\n${traceback("ValueError: teapot is empty")}\ndate,currency,number,currency\nEND`);
    const verdict = await compareBeanPrices("made-up.beancount", []);
    expect(verdict.status).toBe("FAIL");
    expect(verdict.note).toContain("traceback");
    expect(verdict.note).not.toContain("teapot");
  });
});

describe("a journal loaded several times", () => {
  const c = { file: "made-up.beancount", content: "", end: "2026-01-01" };
  /** A ledger whose `check()` is `check()` and whose other answers are all `[]`. */
  const ledger = (check: () => string) => {
    const same = () => "[]";
    return { transactions: same, postings: same, prices: same, check, atCost: same, value: same, holdings: same, free: () => {} };
  };

  test("names no method when every load answers the same, a refusal included", () => {
    const refused = () => {
      throw new Error("refused");
    };
    expect(unstableMethods(() => ledger(refused), c)).toEqual([]);
  });

  test("names a method that answers or throws otherwise on the last load only", () => {
    for (const last of [() => "[1]", () => { throw new Error("no"); }]) {
      let loads = 0;
      const found = unstableMethods(() => {
        const at = ++loads;
        return ledger(() => (at === LOADS ? last() : "[]"));
      }, c);
      expect(found).toEqual(["check"]);
    }
  });

  test("names load when only some loads throw", () => {
    let loads = 0;
    const found = unstableMethods(() => {
      if (++loads === 2) throw new Error("no");
      return ledger(() => "[]");
    }, c);
    expect(found).toEqual(["load"]);
  });
});
