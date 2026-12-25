import assert from "node:assert/strict";
import { test } from "node:test";
import { formatPercent } from "./percent.ts";

test("the sign goes where the language puts it", () => {
  assert.equal(formatPercent(50, "en"), "50%");
  assert.equal(formatPercent(50, "tr"), "%50");
});

test("shows whole numbers", () => {
  assert.equal(formatPercent(0, "tr"), "%0");
  assert.equal(formatPercent(33.6, "tr"), "%34");
  assert.equal(formatPercent(100, "tr"), "%100");
});

test("keeps the digits used by the rest of the interface", () => {
  assert.match(formatPercent(50, "ar"), /50/);
  assert.match(formatPercent(50, "bn"), /50/);
});
