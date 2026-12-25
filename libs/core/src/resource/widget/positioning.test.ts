import { deepEqual } from "node:assert/strict";
import { test } from "node:test";
import { Alignment, type PhysicalMonitor } from "@seelen-ui/types";
import { adjustPositionByPlacement, centerOf, fitIntoMonitor, monitors } from "./positioning.ts";

// a second monitor on the left of the main one, a bit lower
monitors.value = [
  { id: "main", isPrimary: true, rect: { left: 0, top: 0, right: 1920, bottom: 1080 } },
  { id: "left", isPrimary: false, rect: { left: -1920, top: 3, right: 0, bottom: 1083 } },
] as PhysicalMonitor[];

const size = { width: 320, height: 500 };
const above = { originX: Alignment.Center, originY: Alignment.End };

test("a popup opens on the monitor of its anchor", () => {
  // first item of the bar of the main monitor
  deepEqual(adjustPositionByPlacement({ frame: { x: 40, y: 1048, ...size }, ...above }), { x: 0, y: 548, ...size });
  // last item of the bar of the left one
  deepEqual(adjustPositionByPlacement({ frame: { x: -20, y: 1051, ...size }, ...above }), { x: -320, y: 551, ...size });
  // first item of the bar of the left one
  deepEqual(adjustPositionByPlacement({ frame: { x: -1900, y: 1051, ...size }, ...above }), {
    x: -1920,
    y: 551,
    ...size,
  });
});

test("a popup with room around its anchor is not moved", () => {
  deepEqual(adjustPositionByPlacement({ frame: { x: 960, y: 1048, ...size }, ...above }), { x: 800, y: 548, ...size });
  deepEqual(adjustPositionByPlacement({ frame: { x: 300, y: 200, ...size } }), { x: 300, y: 200, ...size });
});

test("an anchor out of the monitors, as the ones of a hidden bar, belongs to the nearest", () => {
  deepEqual(adjustPositionByPlacement({ frame: { x: -1900, y: 1115, ...size }, ...above }), {
    x: -1920,
    y: 583,
    ...size,
  });
  deepEqual(adjustPositionByPlacement({ frame: { x: 40, y: 1112, ...size }, ...above }), { x: 0, y: 580, ...size });
});

test("a popup that grows stays on its monitor", () => {
  const current = { x: 0, y: 548, ...size };
  const grown = { x: -40, y: 448, width: 400, height: 600 };
  deepEqual(fitIntoMonitor(grown, centerOf(current)), { ...grown, x: 0 });
});

test("a popup bigger than its monitor takes the size of it", () => {
  deepEqual(fitIntoMonitor({ x: 100, y: 100, width: 2500, height: 1300 }), { x: 0, y: 0, width: 1920, height: 1080 });
});
