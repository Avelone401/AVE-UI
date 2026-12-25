import assert from "node:assert/strict";
import { beforeEach, test } from "node:test";

import { SlowToStop, STOP_DELAY } from "./slowToStop.ts";

let changes: boolean[];
let playing: SlowToStop;

beforeEach((t) => {
  (t as import("node:test").TestContext).mock.timers.enable({ apis: ["setTimeout"] });
  changes = [];
  playing = new SlowToStop((value) => changes.push(value));
});

test("it starts at once", () => {
  playing.update(true);
  playing.update(true);
  assert.deepEqual(changes, [true]);
});

test("the pause between two songs is not noticed", (t) => {
  playing.update(true);
  playing.update(false);
  t.mock.timers.tick(STOP_DELAY - 1);
  playing.update(true);
  t.mock.timers.tick(STOP_DELAY * 2);
  assert.deepEqual(changes, [true]);
});

test("it stops when the pause is a long one", (t) => {
  playing.update(true);
  playing.update(false);
  t.mock.timers.tick(STOP_DELAY - 1);
  // other changes say again that it's paused
  playing.update(false);
  assert.deepEqual(changes, [true]);
  t.mock.timers.tick(1);
  assert.deepEqual(changes, [true, false]);

  playing.update(true);
  assert.deepEqual(changes, [true, false, true]);
});

test("what never started doesn't stop", (t) => {
  playing.update(false);
  t.mock.timers.tick(STOP_DELAY * 2);
  assert.deepEqual(changes, []);
});
