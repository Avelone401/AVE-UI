import assert from "node:assert/strict";
import { test } from "node:test";
import type { PluginId, ToolbarItem, ToolbarState } from "@seelen-ui/lib/types";
import { getStatusItems, reorderStatusItems } from "./statusItems.ts";

const id = (name: string) => name as PluginId;
const text = { id: "text-1", template: 'return "|"' } as ToolbarItem;

const toolbar: ToolbarState = {
  isReorderDisabled: false,
  left: [id("@seelen/tb-user-menu"), text, id("@default/focused-app"), text, id("@default/focused-app-title")],
  center: [id("@seelen/tb-calendar-popup")],
  right: [id("@seelen/tb-system-tray"), id("@seelen/tb-media-popup"), id("@seelen/tb-notifications")],
};

test("the clock ends on the corner, after the other status items", () => {
  assert.deepEqual(getStatusItems(toolbar, []), [
    // from the left only what is about the window in use is left out
    "@seelen/tb-user-menu",
    "@seelen/tb-system-tray",
    "@seelen/tb-media-popup",
    "@seelen/tb-notifications",
    "@seelen/tb-calendar-popup",
  ]);
});

test("what the dock already shows isn't repeated", () => {
  const items = getStatusItems(toolbar, [id("@seelen/dock-media-popup"), id("@seelen/dock-calendar-popup")]);
  assert.deepEqual(items, ["@seelen/tb-user-menu", "@seelen/tb-system-tray", "@seelen/tb-notifications"]);
});

test("the clock is kept from any side of the toolbar", () => {
  const moved = { ...toolbar, left: [text, id("@seelen/tb-calendar-popup")], center: [text] };
  assert.deepEqual(getStatusItems(moved, []).slice(-2), [text, "@seelen/tb-calendar-popup"]);
});

test("when the clock is in right, its exact position is respected", () => {
  const custom: ToolbarState = {
    isReorderDisabled: false,
    left: [id("@seelen/tb-user-menu")],
    center: [],
    right: [id("@seelen/tb-calendar-popup"), id("@seelen/tb-notifications")],
  };
  assert.deepEqual(getStatusItems(custom, []), [
    "@seelen/tb-user-menu",
    "@seelen/tb-calendar-popup",
    "@seelen/tb-notifications",
  ]);
});

test("reordering right items keeps clock in center and hidden left/dock items intact", () => {
  const next = reorderStatusItems(toolbar, [
    "@seelen/tb-user-menu",
    "@seelen/tb-notifications",
    "@seelen/tb-media-popup",
    "@seelen/tb-calendar-popup",
  ]);
  assert.deepEqual(next.left, toolbar.left);
  assert.deepEqual(next.center, ["@seelen/tb-calendar-popup"]);
  assert.deepEqual(next.right, [
    "@seelen/tb-system-tray",
    "@seelen/tb-notifications",
    "@seelen/tb-media-popup",
  ]);
});

test("dragging user menu from left into right moves it cleanly while preserving separators", () => {
  const next = reorderStatusItems(toolbar, [
    "@seelen/tb-media-popup",
    "@seelen/tb-user-menu",
    "@seelen/tb-notifications",
    "@seelen/tb-calendar-popup",
  ]);
  assert.deepEqual(next.left, [text, id("@default/focused-app"), text, id("@default/focused-app-title")]);
  assert.deepEqual(next.center, ["@seelen/tb-calendar-popup"]);
  assert.deepEqual(next.right, [
    "@seelen/tb-system-tray",
    "@seelen/tb-media-popup",
    "@seelen/tb-user-menu",
    "@seelen/tb-notifications",
  ]);
});

test("dragging clock away from the end moves it into right at its new position", () => {
  const next = reorderStatusItems(toolbar, [
    "@seelen/tb-user-menu",
    "@seelen/tb-calendar-popup",
    "@seelen/tb-media-popup",
    "@seelen/tb-notifications",
  ]);
  assert.deepEqual(next.center, []);
  assert.deepEqual(next.right, [
    "@seelen/tb-system-tray",
    "@seelen/tb-calendar-popup",
    "@seelen/tb-media-popup",
    "@seelen/tb-notifications",
  ]);
});

test("compact clock behaves like the full clock in center and right", () => {
  const compactInCenter: ToolbarState = {
    isReorderDisabled: false,
    left: [id("@seelen/tb-user-menu")],
    center: [id("@default/calendar-popup-compact")],
    right: [id("@seelen/tb-media-popup"), id("@seelen/tb-notifications")],
  };
  assert.deepEqual(getStatusItems(compactInCenter, []), [
    "@seelen/tb-user-menu",
    "@seelen/tb-media-popup",
    "@seelen/tb-notifications",
    "@default/calendar-popup-compact",
  ]);

  const compactInRight: ToolbarState = {
    isReorderDisabled: false,
    left: [id("@seelen/tb-user-menu")],
    center: [],
    right: [id("@default/calendar-popup-compact"), id("@seelen/tb-notifications")],
  };
  assert.deepEqual(getStatusItems(compactInRight, []), [
    "@seelen/tb-user-menu",
    "@default/calendar-popup-compact",
    "@seelen/tb-notifications",
  ]);
});
