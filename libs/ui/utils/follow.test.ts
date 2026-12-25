import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTick } from "node:timers/promises";

import { follow } from "./follow.ts";

function setup() {
  const log: string[] = [];
  const subscribed = Promise.withResolvers<() => void>();
  const loaded = Promise.withResolvers<string>();
  let change: (value: string) => void = () => {};

  const stop = follow<string>({
    subscribe: (cb) => {
      log.push("subscribe");
      change = cb;
      return subscribed.promise;
    },
    load: () => {
      log.push("load");
      return loaded.promise;
    },
    onValue: (value) => log.push(value),
    onError: (error) => log.push(`${error}`),
  });

  return {
    log,
    stop,
    loaded,
    change: (value: string) => change(value),
    listening: async () => {
      subscribed.resolve(() => log.push("unsubscribe"));
      await nextTick();
    },
  };
}

test("the value is asked when the changes are already being heard", async () => {
  const { log, listening, loaded, change } = setup();
  await nextTick();
  assert.deepEqual(log, ["subscribe"], "a change before that would be lost");

  await listening();
  loaded.resolve("first");
  await nextTick();
  change("second");
  assert.deepEqual(log, ["subscribe", "load", "first", "second"]);
});

test("what a change said meanwhile is newer than the answer", async () => {
  const { log, listening, loaded, change } = setup();
  await listening();
  change("new");
  loaded.resolve("old");
  await nextTick();
  assert.deepEqual(log, ["subscribe", "load", "new"]);
});

test("the changes are followed although the first value couldn't be read", async () => {
  const { log, listening, loaded, change } = setup();
  await listening();
  loaded.reject("failed");
  await nextTick();
  change("value");
  assert.deepEqual(log, ["subscribe", "load", "failed", "value"]);
});

test("nothing is said after it is stopped", async () => {
  const { log, listening, loaded, change, stop } = setup();
  await listening();
  (await stop)();
  loaded.resolve("late");
  await nextTick();
  change("late too");
  assert.deepEqual(log, ["subscribe", "load", "unsubscribe"]);
});
