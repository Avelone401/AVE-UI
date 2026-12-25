import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";

import { compareTargetVersion } from "./domain.ts";

const compatibleVersion: string = JSON.parse(readFileSync("libs/core/package.json", "utf8")).version;

describe("compareTargetVersion", () => {
  it("accepts the resources made for the version AVE UI is based on", () => {
    assert.equal(compatibleVersion, "2.9.0");
    assert.equal(compareTargetVersion([2, 9, 0], compatibleVersion), "same");
  });

  it("accepts the resources without a target", () => {
    assert.equal(compareTargetVersion(null, compatibleVersion), "same");
    assert.equal(compareTargetVersion(undefined, compatibleVersion), "same");
  });

  it("detects the resources made for another version", () => {
    assert.equal(compareTargetVersion([2, 8, 13], "2.9.0"), "older");
    assert.equal(compareTargetVersion([1, 10, 0], "2.9.0"), "older");
    assert.equal(compareTargetVersion([2, 9, 1], "2.9.0"), "newer");
    assert.equal(compareTargetVersion([3, 0, 0], "2.9.0"), "newer");
  });
});
