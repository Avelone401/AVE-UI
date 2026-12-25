import assert from "node:assert/strict";
import { test } from "node:test";
import { HideMode, SeelenWegMode, SeelenWegSide, type Settings } from "@seelen-ui/lib/types";
import { getDockLayout, isDockOnMonitor, isSingleBar, isToolbarOnMonitor } from "./dockLayout.ts";

const DOCK = {
  hideMode: HideMode.OnOverlap,
  margin: 8,
  mode: SeelenWegMode.MinContent,
  padding: 8,
  position: SeelenWegSide.Bottom,
  replaceToolbar: false,
  size: 40,
};

function settingsWith(dock: object, monitorsV3: object = {}): Settings {
  return {
    byWidget: { "@seelen/weg": { ...DOCK, enabled: true, ...dock }, "@seelen/fancy-toolbar": { enabled: true } },
    monitorsV3,
  } as unknown as Settings;
}

const off = (widgetId: string) => ({ byWidget: { [widgetId]: { enabled: false } } });

test("as a floating dock the settings of the user are used as they are", () => {
  const { hideMode, margin, mode, padding } = DOCK;
  assert.deepEqual(getDockLayout(DOCK), { hideMode, margin, mode, padding });
});

test("as the only bar it takes the whole width, without margin and with half of the padding", () => {
  const layout = getDockLayout({ ...DOCK, replaceToolbar: true });
  assert.equal(layout.mode, SeelenWegMode.FullWidth);
  assert.equal(layout.margin, 0);
  assert.equal(layout.padding, 4);
  assert.equal(getDockLayout({ ...DOCK, padding: 7, replaceToolbar: true }).padding, 3);
});

test("the only bar has its own space on the screen, unless the user wants to always hide it", () => {
  const hideMode = (hideMode: HideMode) => getDockLayout({ ...DOCK, hideMode, replaceToolbar: true }).hideMode;
  assert.equal(hideMode(HideMode.OnOverlap), HideMode.Never);
  assert.equal(hideMode(HideMode.Never), HideMode.Never);
  assert.equal(hideMode(HideMode.Always), HideMode.Always);
});

test("on the sides it can't be the only bar, the toolbar only has horizontal items", () => {
  assert.equal(isSingleBar({ ...DOCK, replaceToolbar: true }), true);
  assert.equal(isSingleBar({ ...DOCK, position: SeelenWegSide.Left, replaceToolbar: true }), false);
});

test("the toolbar goes away only where there is a dock to take its place", () => {
  assert.equal(isToolbarOnMonitor(settingsWith({}), "m1"), true);
  assert.equal(isToolbarOnMonitor(settingsWith({ replaceToolbar: true }), "m1"), false);
  assert.equal(isToolbarOnMonitor(settingsWith({ enabled: false, replaceToolbar: true }), "m1"), true);

  const withoutDock = settingsWith({ replaceToolbar: true }, { m2: off("@seelen/weg") });
  assert.equal(isDockOnMonitor(withoutDock, "m2"), false);
  assert.equal(isToolbarOnMonitor(withoutDock, "m2"), true);
  assert.equal(isToolbarOnMonitor(withoutDock, "m1"), false);
});

test("the toolbar can be off on a monitor", () => {
  assert.equal(isToolbarOnMonitor(settingsWith({}, { m1: off("@seelen/fancy-toolbar") }), "m1"), false);
});
