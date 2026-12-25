import type { PluginId, ToolbarItem2, ToolbarState } from "@seelen-ui/lib/types";
import { toolbarItemId } from "libs/ui/toolbarVariants.ts";

const CLOCK_IDS = new Set<string>(["@seelen/tb-calendar-popup", "@default/calendar-popup-compact"]);
const isClock = (item: ToolbarItem2): boolean => CLOCK_IDS.has(toolbarItemId(item));

/**
 * What the only bar of the screen shows from the toolbar.
 * When the clock is in `center` or `left`, it ends up at the far right corner.
 * When the clock is in `right`, its position in `right` is respected.
 */
export function getStatusItems(toolbar: ToolbarState, dockPlugins: PluginId[]): ToolbarItem2[] {
  const { left, center, right } = toolbar;
  const clockInRight = right.some(isClock);
  const movedClock = [...left, ...center].find(isClock);
  const items = [...left.filter(isStatusPlugin), ...right, ...center].filter(
    (item) => clockInRight || !isClock(item),
  );
  if (!clockInRight && movedClock) {
    items.push(movedClock);
  }

  // the bundled widgets have one plugin for each bar, e.g. `tb-media-popup` and `dock-media-popup`
  return items.filter(
    (item) => typeof item !== "string" || !dockPlugins.includes(item.replace("/tb-", "/dock-") as PluginId),
  );
}

/**
 * Applies a new visual order of visible status items back onto the underlying `ToolbarState`
 * without losing hidden items (focused-app, inline separators, dock-duplicate plugins).
 */
export function reorderStatusItems(toolbar: ToolbarState, orderedVisibleIds: string[]): ToolbarState {
  const allItems = [...toolbar.left, ...toolbar.center, ...toolbar.right];
  const byId = new Map<string, ToolbarItem2>();
  for (const item of allItems) {
    byId.set(toolbarItemId(item), item);
  }

  const orderedItems = orderedVisibleIds
    .map((id) => byId.get(id))
    .filter((item): item is ToolbarItem2 => item !== undefined);

  const visibleSet = new Set(orderedItems.map(toolbarItemId));
  const origLeftIds = new Set(toolbar.left.map(toolbarItemId));

  // Leading items that originally lived in `left` stay in `left` so splitting bars preserves them.
  const leftVisible: ToolbarItem2[] = [];
  const leftVisibleIds = new Set<string>();
  for (const item of orderedItems) {
    const id = toolbarItemId(item);
    if (origLeftIds.has(id) && !CLOCK_IDS.has(id)) {
      leftVisible.push(item);
      leftVisibleIds.add(id);
    } else {
      break;
    }
  }

  // Keep the clock in `center` when it was already there and remains at the very end.
  const clockWasInCenter = toolbar.center.some(isClock);
  const lastVisibleId = orderedItems.length > 0 ? toolbarItemId(orderedItems[orderedItems.length - 1]!) : null;
  const keepClockInCenter = clockWasInCenter && lastVisibleId !== null && CLOCK_IDS.has(lastVisibleId);

  const rightOrdered = orderedItems.filter((item) => {
    const id = toolbarItemId(item);
    if (leftVisibleIds.has(id)) return false;
    if (keepClockInCenter && CLOCK_IDS.has(id)) return false;
    return true;
  });

  // Rebuild `left`: keep non-visible items (focused-app, separators) and fill kept visible slots in new order.
  let leftCursor = 0;
  const newLeft: ToolbarItem2[] = [];
  for (const item of toolbar.left) {
    const id = toolbarItemId(item);
    if (!visibleSet.has(id)) {
      newLeft.push(item);
    } else if (leftVisibleIds.has(id) && leftCursor < leftVisible.length) {
      newLeft.push(leftVisible[leftCursor++]!);
    }
  }
  while (leftCursor < leftVisible.length) {
    newLeft.push(leftVisible[leftCursor++]!);
  }

  // Rebuild `center`: keep hidden items (and `CLOCK` if it stayed at the end).
  const newCenter: ToolbarItem2[] = toolbar.center.filter((item) => {
    const id = toolbarItemId(item);
    if (keepClockInCenter && CLOCK_IDS.has(id)) return true;
    return !visibleSet.has(id);
  });

  // Rebuild `right`: keep hidden items (like dock-duplicate plugins) in their slots and place `rightOrdered` around them.
  let rightCursor = 0;
  const newRight: ToolbarItem2[] = [];
  for (const item of toolbar.right) {
    const id = toolbarItemId(item);
    if (!visibleSet.has(id)) {
      newRight.push(item);
    } else if (rightCursor < rightOrdered.length) {
      newRight.push(rightOrdered[rightCursor++]!);
    }
  }
  while (rightCursor < rightOrdered.length) {
    newRight.push(rightOrdered[rightCursor++]!);
  }

  return {
    ...toolbar,
    left: newLeft,
    center: newCenter,
    right: newRight,
  };
}

/** The left of the toolbar is mostly about the window in use, and that is already marked between the apps. */
function isStatusPlugin(item: ToolbarItem2): boolean {
  return typeof item === "string" && !item.startsWith("@default/focused-app");
}
