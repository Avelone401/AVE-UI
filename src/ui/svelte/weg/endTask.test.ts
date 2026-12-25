import assert from "node:assert/strict";
import { test } from "node:test";
import { getTasksToEnd } from "./endTask.ts";

const win = (id: string, processId: number, path: string | null) => ({ id, process: { id: processId, path } });
const ids = (windows: ReturnType<typeof win>[]) => getTasksToEnd(windows).map((w) => w.id);

test("a program with many windows is a single task", () => {
  assert.deepEqual(ids([win("a", 1, "C:\\App\\app.exe"), win("b", 1, "C:\\App\\app.exe")]), ["a"]);
});

test("every running instance of a program is a task", () => {
  assert.deepEqual(ids([win("a", 1, "C:\\App\\app.exe"), win("b", 2, "C:\\App\\app.exe")]), ["a", "b"]);
});

test("the desktop and the bars can't be ended", () => {
  assert.deepEqual(ids([win("a", 1, "C:\\Windows\\Explorer.EXE")]), []);
  assert.deepEqual(ids([win("a", 1, "C:\\Program Files\\AVE UI\\ave-ui.exe")]), []);
});

test("every window of the UWP apps is a task, a single program owns all of them", () => {
  const frame = "C:\\Windows\\System32\\ApplicationFrameHost.exe";
  assert.deepEqual(ids([win("a", 1, frame), win("b", 1, frame)]), ["a", "b"]);
});

test("a program without a known path can be ended", () => {
  assert.deepEqual(ids([win("a", 1, null)]), ["a"]);
});
