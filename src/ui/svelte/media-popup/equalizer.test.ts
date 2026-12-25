import assert from "node:assert/strict";
import { test } from "node:test";
import { bandLabel, gainLabel, isAttached, presetOf, PRESETS, withGain } from "./equalizer.ts";

test("every preset has a valid gain for each of the ten bands", () => {
  for (const [name, gains] of Object.entries(PRESETS)) {
    assert.equal(gains.length, 10, name);
    assert.ok(gains.every((gain) => Math.abs(gain) <= 12), name);
  }
  assert.ok(PRESETS.flat.every((gain) => gain === 0));
});

test("the preset is recognized by its gains, anything else is the one of the user", () => {
  for (const [name, gains] of Object.entries(PRESETS)) {
    assert.equal(presetOf([...gains]), name);
  }
  assert.equal(presetOf([...PRESETS.bass.slice(0, 9), 1]), "custom");
  assert.equal(presetOf([]), "custom");
});

test("changing a band leaves the others and the original list alone", () => {
  const gains = [0, 1, 2];
  assert.deepEqual(withGain(gains, 1, -4), [0, -4, 2]);
  assert.deepEqual(gains, [0, 1, 2]);
});

test("bands are named shortly", () => {
  assert.deepEqual([31, 500, 1000, 16000].map(bandLabel), ["31", "500", "1k", "16k"]);
});

test("gains show their sign", () => {
  assert.deepEqual([3, 0, -4, 1.5].map(gainLabel), ["+3", "0", "−4", "+1.5"]);
});

test("a device is attached when its id ends with one of the ids of Equalizer APO", () => {
  const attached = ["{3be790bf-4a9d-4c6a-9c19-0f4be1a8b8d1}"];
  assert.equal(isAttached("{0.0.0.00000000}.{3BE790BF-4a9d-4c6a-9c19-0f4be1a8b8d1}", attached), true);
  assert.equal(isAttached("{0.0.0.00000000}.{4512048b-d249-4e94-9ca2-cb2b42c8dbf1}", attached), false);
  assert.equal(isAttached("{0.0.0.00000000}.{4512048b-d249-4e94-9ca2-cb2b42c8dbf1}", []), false);
});
