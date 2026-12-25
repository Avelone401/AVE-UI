import { type Rect, SeelenWegSide } from "@seelen-ui/lib/types";
import assert from "node:assert/strict";
import { test } from "node:test";

import { isDesktop, isMouseOnEdge, isMouseOverDock, isStartMenu } from "./autoHide.ts";

const APPS_MENU = { widgetId: "@seelen/apps-menu", webviewWindowId: "10" };
const CALENDAR = { widgetId: "@seelen/calendar-popup", webviewWindowId: "11" };

function foreground(id: string, exe: string | null, windowClass = "") {
  return { id, exe, class: windowClass };
}

test("only the start menus count as a start menu", () => {
  const widgets = [APPS_MENU, CALENDAR];
  const windowsApps = "C:\\Windows\\SystemApps\\";
  assert.equal(isStartMenu(foreground("1", `${windowsApps}StartMenuExperienceHost.exe`), widgets), true);
  assert.equal(isStartMenu(foreground("1", `${windowsApps}SearchHost.exe`), widgets), true);
  assert.equal(isStartMenu(foreground("10", "C:\\AVE UI\\ave-ui.exe"), widgets), true);

  assert.equal(isStartMenu(foreground("11", "C:\\AVE UI\\ave-ui.exe"), widgets), false);
  assert.equal(isStartMenu(foreground("1", `${windowsApps}ScreenClippingHost.exe`), widgets), false);
  assert.equal(isStartMenu(foreground("0", null), widgets), false);
});

test("the desktop is the one of the explorer, not its folders", () => {
  const explorer = "C:\\Windows\\explorer.exe";
  assert.equal(isDesktop(foreground("1", explorer, "Progman")), true);
  assert.equal(isDesktop(foreground("1", explorer, "WorkerW")), true);
  assert.equal(isDesktop(foreground("1", explorer, "CabinetWClass")), false);
});

test("the mouse has to touch the edge of the dock", () => {
  // a screen on the left of the primary one
  const screen = { left: -1920, top: 3, right: 0, bottom: 1083 };
  const at = (x: number, y: number, side: SeelenWegSide) => isMouseOnEdge({ x, y }, screen, side, null);

  assert.equal(at(-900, 1082, SeelenWegSide.Bottom), true);
  assert.equal(at(-900, 1080, SeelenWegSide.Bottom), true);
  assert.equal(at(-900, 1070, SeelenWegSide.Bottom), false);
  assert.equal(at(-900, 3, SeelenWegSide.Bottom), false);
  assert.equal(at(-900, 3, SeelenWegSide.Top), true);
  assert.equal(at(-1920, 500, SeelenWegSide.Left), true);
  assert.equal(at(-1, 500, SeelenWegSide.Right), true);

  assert.equal(at(500, 1082, SeelenWegSide.Bottom), false, "on the other screen");
});

test("the first pixels of the next screen aren't the edge of this one", () => {
  const screen = { left: 0, top: 0, right: 1920, bottom: 1080 };
  const at = (x: number, y: number, side: SeelenWegSide) => isMouseOnEdge({ x, y }, screen, side, null);

  assert.equal(at(1919, 500, SeelenWegSide.Right), true);
  assert.equal(at(1920, 500, SeelenWegSide.Right), false);
  assert.equal(at(-1, 500, SeelenWegSide.Left), false);
  assert.equal(at(500, -1, SeelenWegSide.Top), false);
  assert.equal(at(500, 1080, SeelenWegSide.Bottom), false);

  assert.equal(at(1919, 1079, SeelenWegSide.Bottom), true);
  assert.equal(at(1920, 1079, SeelenWegSide.Bottom), false);

  const dock = { ...screen, top: 1020 };
  assert.equal(isMouseOverDock({ x: 1920, y: 1050 }, screen, SeelenWegSide.Bottom, dock, null), false);
});

test("the rest of the edge is free when the dock shares it", () => {
  const screen = { left: 0, top: 0, right: 1920, bottom: 1080 };
  const span = { start: 600, end: 1300 };
  const at = (x: number) => isMouseOnEdge({ x, y: 1079 }, screen, SeelenWegSide.Bottom, span);

  assert.equal(at(600), true);
  assert.equal(at(960), true);
  assert.equal(at(1900), false);
  assert.equal(at(20), false);

  const vertical = { start: 300, end: 700 };
  assert.equal(isMouseOnEdge({ x: 0, y: 500 }, screen, SeelenWegSide.Left, vertical), true);
  assert.equal(isMouseOnEdge({ x: 0, y: 900 }, screen, SeelenWegSide.Left, vertical), false);
});

test("the mouse is over the dock all the way from the edge of the screen to it", () => {
  const screen = { left: 0, top: 0, right: 1920, bottom: 1080 };
  // the toolbar is between the dock and the edge
  const dock = { left: 0, top: 986, right: 1920, bottom: 1048 };
  const span = { start: 700, end: 1200 };
  const at = (x: number, y: number) => isMouseOverDock({ x, y }, screen, SeelenWegSide.Bottom, dock, span);

  assert.equal(at(900, 1079), true);
  assert.equal(at(900, 1060), true);
  assert.equal(at(900, 990), true);

  assert.equal(at(900, 980), false);
  assert.equal(at(600, 1000), false);
  assert.equal(at(1300, 1079), false);
});

test("the mouse can be over a dock of any side", () => {
  const screen = { left: -1920, top: 3, right: 0, bottom: 1083 };
  const span = null;
  const over = (side: SeelenWegSide, dock: Rect, x: number, y: number) =>
    isMouseOverDock({ x, y }, screen, side, dock, span);

  const left = { ...screen, right: -1860 };
  assert.equal(over(SeelenWegSide.Left, left, -1900, 500), true);
  assert.equal(over(SeelenWegSide.Left, left, -1800, 500), false);

  const right = { ...screen, left: -60 };
  assert.equal(over(SeelenWegSide.Right, right, -30, 500), true);
  assert.equal(over(SeelenWegSide.Right, right, -90, 500), false);

  const top = { ...screen, bottom: 63 };
  assert.equal(over(SeelenWegSide.Top, top, -900, 40), true);
  assert.equal(over(SeelenWegSide.Top, top, -900, 90), false);

  // other screen
  assert.equal(over(SeelenWegSide.Bottom, { ...screen, top: 1023 }, 500, 1050), false);
});
