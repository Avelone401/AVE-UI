import type { Plugin, PluginId, ToolbarItem2, ToolbarState } from "@seelen-ui/lib/types";
import { toolbarItemId, type ToolbarZone } from "../../../../../../../../libs/ui/toolbarVariants.ts";
import { getStatusItems, reorderStatusItems } from "../../../../../../svelte/weg/state/statusItems.ts";

export function moveArrayItem<T>(items: T[], fromIndex: number, toIndex: number): T[] {
  if (
    fromIndex < 0 ||
    toIndex < 0 ||
    fromIndex >= items.length ||
    toIndex >= items.length ||
    fromIndex === toIndex
  ) {
    return items;
  }
  const next = [...items];
  const [moved] = next.splice(fromIndex, 1);
  if (moved === undefined) return items;
  next.splice(toIndex, 0, moved);
  return next;
}

export function moveItemInZone(
  toolbar: ToolbarState,
  zone: ToolbarZone,
  fromIndex: number,
  toIndex: number,
): ToolbarState {
  const nextZone = moveArrayItem(toolbar[zone], fromIndex, toIndex);
  if (nextZone === toolbar[zone]) return toolbar;
  return { ...toolbar, [zone]: nextZone };
}

export function moveItemToZone(
  toolbar: ToolbarState,
  fromZone: ToolbarZone,
  itemId: string,
  toZone: ToolbarZone,
): ToolbarState {
  if (fromZone === toZone) return toolbar;
  const item = toolbar[fromZone].find((entry) => toolbarItemId(entry) === itemId);
  if (!item) return toolbar;

  return {
    ...toolbar,
    [fromZone]: toolbar[fromZone].filter((entry) => toolbarItemId(entry) !== itemId),
    [toZone]: [...toolbar[toZone], item],
  };
}

export function moveStatusItem(
  toolbar: ToolbarState,
  dockPlugins: PluginId[],
  fromIndex: number,
  toIndex: number,
): ToolbarState {
  const visibleIds = getStatusItems(toolbar, dockPlugins).map(toolbarItemId);
  const reorderedIds = moveArrayItem(visibleIds, fromIndex, toIndex);
  if (reorderedIds === visibleIds) return toolbar;
  return reorderStatusItems(toolbar, reorderedIds);
}

export function activePluginIds(toolbar: ToolbarState): Set<PluginId> {
  const ids = new Set<PluginId>();
  for (const item of [...toolbar.left, ...toolbar.center, ...toolbar.right]) {
    if (typeof item === "string") {
      ids.add(item);
    }
  }
  return ids;
}

export function availableToolbarPlugins(toolbar: ToolbarState, allToolbarPlugins: Plugin[]): Plugin[] {
  const active = activePluginIds(toolbar);
  return allToolbarPlugins.filter((plugin) => !active.has(plugin.id));
}

export function isPluginEntry(item: ToolbarItem2): item is PluginId {
  return typeof item === "string";
}
