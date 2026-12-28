import { expect, test } from "bun:test";
import { generatedBeanTree } from "./bean-tree-fuzz.ts";

test("seeded multi trees can replay both nested and wildcard layouts without prior draws", () => {
  const literal = generatedBeanTree(23, 0);
  expect(literal.files.map((f) => f.name).sort()).toEqual(["branch/deep/part.bean", "branch/entry.bean", "main.bean", "sibling/part.bean"]);
  expect(literal.control).toBeUndefined();
  const wildcard = generatedBeanTree(23, 2);
  expect(wildcard.files.find((f) => f.name === wildcard.main)?.text).toContain('include "parts/**/*.bean"');
  expect(wildcard.control?.walk).toHaveLength(3);
  expect(generatedBeanTree(23, 2)).toEqual(wildcard);
  expect(generatedBeanTree(24, 2)).not.toEqual(wildcard);
});
