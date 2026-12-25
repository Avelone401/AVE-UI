import assert from "node:assert/strict";
import { test } from "node:test";

import { layoutBars, toBars } from "./bars.ts";

test("with fewer bars than bands, each bar shows its loudest band", () => {
  assert.deepEqual(toBars([10, 80, 30, 40, 0, 5], 3), [80, 40, 5]);
  // no band is left out when they can't be shared equally
  assert.deepEqual(toBars([1, 2, 3, 90, 5], 2), [2, 90]);
  assert.deepEqual(toBars([7, 8, 9], 3), [7, 8, 9]);
});

test("with more bars than bands, the ones between two bands go from one to the other", () => {
  assert.deepEqual(toBars([0, 100, 20], 5), [0, 50, 100, 60, 20]);
  assert.deepEqual(toBars([40], 3), [40, 40, 40]);
});

test("without sound the bars are still there", () => {
  assert.deepEqual(toBars([], 3), [0, 0, 0]);
});

test("the bars fill the width, all of them with the same size", () => {
  // 12 bars of 2 pixels and the 11 spaces between them
  assert.deepEqual(layoutBars(35, 2, 1), { count: 12, start: 0 });
  // what is left over is shared by both sides
  assert.deepEqual(layoutBars(37, 2, 1), { count: 12, start: 1 });
  assert.deepEqual(layoutBars(38, 2, 1), { count: 13, start: 0 });
});

test("without room there are no bars", () => {
  assert.deepEqual(layoutBars(0, 2, 1), { count: 0, start: 0 });
});
