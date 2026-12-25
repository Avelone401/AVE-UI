import assert from "node:assert/strict";
import { test } from "node:test";
import type { PluginId, ToolbarItem, ToolbarState } from "@seelen-ui/lib/types";
import {
  addPluginToToolbar,
  defaultToolbarState,
  getOtherVariant,
  isCompactVariant,
  removeItemFromToolbar,
  replaceVariantInToolbar,
  TOOLBAR_VARIANTS,
  withItem,
} from "./toolbarVariants.ts";

const id = (text: string) => text as PluginId;

test("all six variant pairs resolve both ways", () => {
  assert.equal(TOOLBAR_VARIANTS.length, 6);
  for (const [full, compact] of TOOLBAR_VARIANTS) {
    assert.equal(getOtherVariant(full), compact);
    assert.equal(getOtherVariant(compact), full);
    assert.equal(isCompactVariant(full), false);
    assert.equal(isCompactVariant(compact), true);
  }
  assert.equal(getOtherVariant("@seelen/tb-notifications"), null);
});

test("withItem replaces any sibling variant in place", () => {
  for (const [full, compact] of TOOLBAR_VARIANTS) {
    assert.deepEqual(withItem([id("@a/a"), full, id("@a/b")], compact), ["@a/a", compact, "@a/b"]);
    assert.deepEqual(withItem([compact, id("@a/b")], full), [full, "@a/b"]);
  }
});

test("addPluginToToolbar adds, deduplicates, and replaces across zones", () => {
  const base: ToolbarState = {
    isReorderDisabled: false,
    left: [id("@seelen/tb-user-menu")],
    center: [id("@seelen/tb-calendar-popup")],
    right: [id("@default/power")],
  };

  // Already present -> unchanged
  const dup = addPluginToToolbar(base, id("@default/power"));
  assert.equal(dup.replaced, false);
  assert.deepEqual(dup.state, base);

  // Sibling variant in left -> replaced in left
  const swappedLeft = addPluginToToolbar(base, id("@default/user-menu-compact"));
  assert.equal(swappedLeft.replaced, true);
  assert.deepEqual(swappedLeft.state.left, ["@default/user-menu-compact"]);
  assert.deepEqual(swappedLeft.state.right, ["@default/power"]);

  // Sibling variant in right -> replaced in right
  const swappedRight = addPluginToToolbar(swappedLeft.state, id("@default/power-compact"));
  assert.equal(swappedRight.replaced, true);
  assert.deepEqual(swappedRight.state.right, ["@default/power-compact"]);

  // Brand new -> appended to requested zone
  const added = addPluginToToolbar(swappedRight.state, id("@default/memory-usage"));
  assert.equal(added.replaced, false);
  assert.deepEqual(added.state.right, ["@default/power-compact", "@default/memory-usage"]);

  // Swap memory-usage -> memory-usage-compact in place
  const swappedMemory = addPluginToToolbar(added.state, id("@default/memory-usage-compact"));
  assert.equal(swappedMemory.replaced, true);
  assert.deepEqual(swappedMemory.state.right, ["@default/power-compact", "@default/memory-usage-compact"]);

  // Swap calendar-popup -> calendar-popup-compact in place (center)
  const swappedClock = addPluginToToolbar(swappedMemory.state, id("@default/calendar-popup-compact"));
  assert.equal(swappedClock.replaced, true);
  assert.deepEqual(swappedClock.state.center, ["@default/calendar-popup-compact"]);
});

test("replaceVariantInToolbar and removeItemFromToolbar preserve inline items", () => {
  const sep = { id: "sep-1", template: 'return "|"' } as ToolbarItem;
  const toolbar: ToolbarState = {
    isReorderDisabled: false,
    left: [id("@seelen/tb-user-menu"), sep],
    center: [],
    right: [id("@seelen/tb-keyboard-selector"), id("@default/power")],
  };

  const replaced = replaceVariantInToolbar(
    toolbar,
    "@seelen/tb-keyboard-selector",
    id("@default/keyboard-selector-compact"),
  );
  assert.deepEqual(replaced.right, ["@default/keyboard-selector-compact", "@default/power"]);
  assert.deepEqual(replaced.left, ["@seelen/tb-user-menu", sep]);

  const removed = removeItemFromToolbar(replaced, "@default/power");
  assert.deepEqual(removed.right, ["@default/keyboard-selector-compact"]);
});

test("defaultToolbarState returns expected groups", () => {
  const state = defaultToolbarState();
  assert.equal(state.isReorderDisabled, false);
  assert.ok(state.left.includes(id("@seelen/tb-user-menu")));
  assert.deepEqual(state.center, ["@seelen/tb-calendar-popup"]);
  assert.ok(state.right.includes(id("@default/power")));
});
