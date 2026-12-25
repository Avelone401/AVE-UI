import assert from "node:assert/strict";
import { beforeEach, test } from "node:test";
import { STAY_TIME, StayDetector } from "./stayDetector.ts";

let stayed: string[];
let detector: StayDetector<string>;

beforeEach((t) => {
  (t as import("node:test").TestContext).mock.timers.enable({ apis: ["setTimeout"] });
  stayed = [];
  detector = new StayDetector((target) => stayed.push(target));
});

test("staying over something is noticed once", (t) => {
  detector.over("a");
  t.mock.timers.tick(STAY_TIME - 1);
  detector.over("a");
  assert.deepEqual(stayed, []);

  t.mock.timers.tick(1);
  assert.deepEqual(stayed, ["a"]);

  detector.over("a");
  t.mock.timers.tick(STAY_TIME * 2);
  assert.deepEqual(stayed, ["a"]);
});

test("passing over something is not staying on it", (t) => {
  detector.over("a");
  t.mock.timers.tick(STAY_TIME - 1);
  detector.over("b");
  t.mock.timers.tick(STAY_TIME - 1);
  detector.over(null);
  t.mock.timers.tick(STAY_TIME * 2);
  assert.deepEqual(stayed, []);
});

test("coming back starts again", (t) => {
  detector.over("a");
  t.mock.timers.tick(STAY_TIME);
  detector.leave();
  detector.over("a");
  t.mock.timers.tick(STAY_TIME);
  assert.deepEqual(stayed, ["a", "a"]);
});

test("it knows what is under the file", () => {
  assert.equal(detector.isOver("a"), false);
  detector.over("a");
  assert.equal(detector.isOver("a"), true);
  detector.leave();
  assert.equal(detector.isOver("a"), false);
});
