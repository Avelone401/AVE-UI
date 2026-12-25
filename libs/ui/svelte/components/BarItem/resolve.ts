import type { Plugin, ToolbarItem, ToolbarItem2 } from "@seelen-ui/lib/types";

export interface ResolvedBarItem {
  module: ToolbarItem;
  pluginId?: string;
}

/** An entry of the toolbar is an item made by the user or the id of a plugin, `null` if it isn't installed. */
export function resolveBarItem(entry: ToolbarItem2, plugins: Plugin[]): ResolvedBarItem | null {
  if (typeof entry !== "string") {
    return { module: entry };
  }
  const plugin = plugins.find((p) => p.id === entry);
  return plugin ? { module: { ...(plugin.plugin as ToolbarItem), id: plugin.id }, pluginId: plugin.id } : null;
}
