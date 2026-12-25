import assert from "node:assert/strict";
import { test } from "node:test";
import type { Plugin, PluginId, ToolbarItem, ToolbarState } from "@seelen-ui/lib/types";
import {
  activePluginIds,
  availableToolbarPlugins,
  moveItemInZone,
  moveItemToZone,
  moveStatusItem,
} from "./itemsDomain.ts";

const id = (text: string) => text as PluginId;
const sep = { id: "sep-1", template: 'return "|"' } as ToolbarItem;

const base: ToolbarState = {
  isReorderDisabled: false,
  left: [id("@seelen/tb-user-menu"), sep, id("@default/focused-app")],
  center: [id("@seelen/tb-calendar-popup")],
  right: [id("@seelen/tb-system-tray"), id("@default/power"), id("@seelen/tb-notifications")],
};

test("moveItemInZone reorders items within the specified zone", () => {
  const next = moveItemInZone(base, "right", 2, 0);
  assert.deepEqual(next.right, [
    "@seelen/tb-notifications",
    "@seelen/tb-system-tray",
    "@default/power",
  ]);
  assert.deepEqual(next.left, base.left);
  assert.deepEqual(next.center, base.center);
});

test("moveItemInZone ignores out-of-bounds or no-op moves", () => {
  assert.equal(moveItemInZone(base, "right", 1, 1), base);
  assert.equal(moveItemInZone(base, "right", -1, 0), base);
  assert.equal(moveItemInZone(base, "right", 0, 9), base);
});

test("moveItemToZone moves an item between zones", () => {
  const next = moveItemToZone(base, "right", "@default/power", "left");
  assert.deepEqual(next.left, [id("@seelen/tb-user-menu"), sep, id("@default/focused-app"), id("@default/power")]);
  assert.deepEqual(next.right, ["@seelen/tb-system-tray", "@seelen/tb-notifications"]);
});

test("moveStatusItem reorders merged-bar visible items while preserving hidden ones", () => {
  const dockPlugins = [id("@seelen/dock-system-tray")];
  // visible order: user-menu (0), power (1), notifications (2), calendar-popup (3)
  const next = moveStatusItem(base, dockPlugins, 2, 1);
  assert.deepEqual(next.left, base.left);
  assert.deepEqual(next.center, ["@seelen/tb-calendar-popup"]);
  assert.deepEqual(next.right, [
    "@seelen/tb-system-tray",
    "@seelen/tb-notifications",
    "@default/power",
  ]);
});

test("activePluginIds and availableToolbarPlugins exclude inline items and active plugins", () => {
  const active = activePluginIds(base);
  assert.ok(active.has(id("@seelen/tb-user-menu")));
  assert.ok(active.has(id("@default/power")));
  assert.equal(active.has(id("sep-1")), false);

  const mockPlugins = [
    { id: id("@default/power") },
    { id: id("@default/power-compact") },
    { id: id("@default/memory-usage") },
  ] as Plugin[];

  assert.deepEqual(
    availableToolbarPlugins(base, mockPlugins).map((p) => p.id),
    ["@default/power-compact", "@default/memory-usage"],
  );
});
