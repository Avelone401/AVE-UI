import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTick } from "node:timers/promises";

import { whileVisible } from "./whileVisible.ts";

class FakeWidget {
  #callbacks = new Set<(visible: boolean) => void>();
  constructor(public visible: boolean) {}

  onVisibilityChange(cb: (visible: boolean) => void): () => void {
    this.#callbacks.add(cb);
    return () => this.#callbacks.delete(cb);
  }

  async set(visible: boolean) {
    this.visible = visible;
    this.#callbacks.forEach((cb) => cb(visible));
    await nextTick();
  }
}

test("it only runs while the widget can be seen", async () => {
  const calls: string[] = [];
  const widget = new FakeWidget(false);
  whileVisible(widget, () => {
    calls.push("start");
    return Promise.resolve(() => calls.push("stop"));
  });
  await nextTick();
  assert.deepEqual(calls, []);

  await widget.set(true);
  assert.deepEqual(calls, ["start"]);
  await widget.set(false);
  assert.deepEqual(calls, ["start", "stop"]);
  await widget.set(true);
  assert.deepEqual(calls, ["start", "stop", "start"]);
});

test("a widget that is already shown starts it at once", async () => {
  const calls: string[] = [];
  const widget = new FakeWidget(true);
  const end = whileVisible(widget, () => {
    calls.push("start");
    return Promise.resolve(() => calls.push("stop"));
  });
  await nextTick();
  assert.deepEqual(calls, ["start"]);

  // e.g. what was drawn is not there anymore
  end();
  await nextTick();
  assert.deepEqual(calls, ["start", "stop"]);
  await widget.set(false);
  await widget.set(true);
  assert.deepEqual(calls, ["start", "stop"]);
});

test("what is still starting when the widget hides is stopped too", async () => {
  const calls: string[] = [];
  const widget = new FakeWidget(true);
  const started = Promise.withResolvers<() => void>();
  whileVisible(widget, () => started.promise);

  await widget.set(false);
  started.resolve(() => calls.push("stop"));
  await nextTick();
  assert.deepEqual(calls, ["stop"]);
});

test("a start that failed is tried again the next time", async () => {
  const calls: string[] = [];
  const widget = new FakeWidget(true);
  whileVisible(widget, () => {
    calls.push("start");
    return Promise.reject(new Error("on purpose"));
  });
  await widget.set(false);
  await widget.set(true);
  assert.deepEqual(calls, ["start", "start"]);
});
