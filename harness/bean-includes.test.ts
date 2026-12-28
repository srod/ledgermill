import { expect, test } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { compareBeanTree } from "./bean-includes.ts";
import { decodeCsv } from "./lib.ts";

const open = "2034-05-01 open Assets:Cash\n2034-05-01 open Equity:Float\n";
const receipt = (amount: number) => `2034-05-02 * "Receipt ${amount}"\n  Assets:Cash  ${amount} EUR\n  Equity:Float\n`;

test("tree comparison keeps duplicate basenames distinct and selects a root after its children", async () => {
  const files = [
    { name: "right/part.bean", text: receipt(2) },
    { name: "main.bean", text: `${open}include "left/part.bean"\ninclude "right/part.bean"\n` },
    { name: "left/part.bean", text: receipt(1) },
  ];
  expect(await compareBeanTree({ name: "duplicate-basename", files, main: "main.bean" })).toEqual({ status: "PASS", note: "" });
});

test("a raw walk with the right basenames and wrong directories fails before public sorting", async () => {
  const files = [
    { name: "left/part.bean", text: receipt(1) },
    { name: "right/part.bean", text: receipt(2) },
    { name: "main.bean", text: `${open}include "right/part.bean"\ninclude "left/part.bean"\n` },
  ];
  const v = await compareBeanTree({
    name: "wrong-walk", files, main: "main.bean",
    raw: { walk: ["left/part.bean:1 Receipt 1", "right/part.bean:1 Receipt 2"] },
  });
  expect(v.status).toBe("FAIL");
  expect(v.note).toContain("raw transaction walk");
  expect(v.note).toContain("right/part.bean:1");
});

test("a located reference rejection is not accepted when the harness expected a clean check", async () => {
  const v = await compareBeanTree({
    name: "unexpected-diagnostic", main: "main.bean",
    files: [{ name: "main.bean", text: `${open}include "not-supplied.bean"\n${receipt(1)}` }],
  });
  expect(v.status).toBe("FAIL");
  expect(v.note).toContain("bean-check: expected exit 0, got 1");
});

test("public ordering cannot hide the wrong tied price walk", async () => {
  const main = "main.bean";
  const v = await compareBeanTree({
    name: "wrong-price-walk", main,
    files: [
      { name: main, text: 'include "parts/*.bean"\n' },
      { name: "parts/a.bean", text: "2034-05-01 price ITEM  10 EUR\n" },
      { name: "parts/z.bean", text: "2034-05-01 price ITEM  20 EUR\n" },
    ],
    control: { edits: { [main]: 'include "parts/z.bean"\ninclude "parts/a.bean"\n' } },
  });
  expect(v.status).toBe("FAIL");
  expect(v.note).toContain("prices (reference walk)");
});

test.each([
  ["timeout", "exit 124", "expected exit 0, got 124"],
  ["bean-check", "exit 127", "cannot run bean-check (exit 127)"],
  ["bean-check", "printf '\\377' >&2", "cannot decode reference output as UTF-8"],
  ["bean-check", "printf 'Traceback (most recent call last):\\n' >&2", "wrapper stripped output"],
  ["bean-query", "printf 'not a CSV header\\n'", "bean-query header"],
])("the tree harness fails closed on %s output", async (tool, script, note) => {
  const bin = mkdtempSync(join(tmpdir(), "ledgermill-fake-reference-"));
  try {
    writeFileSync(join(bin, tool), `#!/bin/sh\n${script}\n`, { mode: 0o700 });
    const path = join(import.meta.dir, "bean-includes.ts");
    const tree = { name: "bad-tool", main: "main.bean", files: [{ name: "main.bean", text: open }] };
    const child = Bun.spawn([process.execPath, "-e", `import { compareBeanTree } from ${JSON.stringify(path)}; console.log(JSON.stringify(await compareBeanTree(${JSON.stringify(tree)})));`], {
      env: { ...process.env, PATH: `${bin}:${process.env.PATH}` }, stdout: "pipe", stderr: "inherit",
    });
    const [exit, output] = await Promise.all([child.exited, new Response(child.stdout).json()]);
    expect(exit).toBe(0);
    expect(output).toMatchObject({ status: "FAIL", note: expect.stringContaining(note) });
  } finally {
    rmSync(bin, { recursive: true, force: true });
  }
});

test("tree CSV rejects a truncated quoted path instead of returning a partial row", () => {
  expect(() => decodeCsv('filename,lineno\r\n"left/part.bean,3', true)).toThrow("malformed CSV");
});
