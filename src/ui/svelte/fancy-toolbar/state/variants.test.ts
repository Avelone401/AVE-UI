import assert from "node:assert/strict";
import { test } from "node:test";
import type { PluginId, ToolbarItem2 } from "@seelen-ui/lib/types";

import { withItem } from "./variants.ts";

const id = (text: string) => text as PluginId;
const NAMED = id("@default/discord-voice");
const COMPACT = id("@default/discord-voice-compact");

test("a new item goes to the end", () => {
  assert.deepEqual(withItem([id("@a/a"), id("@a/b")], NAMED), ["@a/a", "@a/b", NAMED]);
});

test("another version of an item takes its place", () => {
  assert.deepEqual(withItem([id("@a/a"), NAMED, id("@a/b")], COMPACT), ["@a/a", COMPACT, "@a/b"]);
  assert.deepEqual(withItem([COMPACT, id("@a/b")], NAMED), [NAMED, "@a/b"]);
});

test("items that only have a similar id are not versions of the same", () => {
  const app = id("@default/focused-app");
  const title = id("@default/focused-app-title");
  assert.deepEqual(withItem([app], title), [app, title]);
});

test("the items made by the user are kept", () => {
  const custom = { id: "1", template: "return 1" } as ToolbarItem2;
  assert.deepEqual(withItem([custom, NAMED], COMPACT), [custom, COMPACT]);
});
