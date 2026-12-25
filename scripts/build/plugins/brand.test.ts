import assert from "node:assert/strict";
import { globSync, readFileSync } from "node:fs";
import { describe, it } from "node:test";
import yaml from "js-yaml";

import { applyBrand } from "./brand.ts";

const examples: [string, string][] = JSON.parse(readFileSync("libs/utils/src/brand.examples.json", "utf8"));

function keysOf(value: unknown): unknown {
  if (value === null || typeof value !== "object") return null;
  return Object.fromEntries(Object.entries(value).map(([key, child]) => [key, keysOf(child)]));
}

describe("applyBrand", () => {
  for (const [original, expected] of examples) {
    it(`${JSON.stringify(original)}`, () => {
      assert.equal(applyBrand(original), expected);
    });
  }

  it("replaces every name of the interface translations and keeps their keys", () => {
    const files = globSync("src/ui/*/*/i18n/translations/*.yml");
    assert.ok(files.length > 500);
    for (const file of files) {
      const original = readFileSync(file, "utf8");
      const branded = applyBrand(original);
      assert.ok(!branded.includes("Seelen"), file);
      assert.ok(!/AVE UI\s+UI/i.test(branded), file);
      assert.deepEqual(keysOf(yaml.load(branded)), keysOf(yaml.load(original)), file);
    }
  });
});
