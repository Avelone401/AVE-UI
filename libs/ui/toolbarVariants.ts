import type { PluginId, ToolbarItem, ToolbarItem2, ToolbarState } from "@seelen-ui/lib/types";

export type ToolbarZone = "left" | "center" | "right";

/** Items that show the same thing in another way, so only one of them is useful at a time. */
export const TOOLBAR_VARIANTS: readonly (readonly [PluginId, PluginId])[] = [
  ["@default/discord-voice", "@default/discord-voice-compact"],
  ["@default/power", "@default/power-compact"],
  ["@default/memory-usage", "@default/memory-usage-compact"],
  ["@seelen/tb-user-menu", "@default/user-menu-compact"],
  ["@seelen/tb-keyboard-selector", "@default/keyboard-selector-compact"],
  ["@seelen/tb-calendar-popup", "@default/calendar-popup-compact"],
] as unknown as readonly (readonly [PluginId, PluginId])[];

export function toolbarItemId(item: ToolbarItem2): string {
  return typeof item === "string" ? item : item.id;
}

export function isCompactVariant(id: string): boolean {
  return id.endsWith("-compact");
}

export function getOtherVariant(id: string): PluginId | null {
  const pair = TOOLBAR_VARIANTS.find((ids) => (ids as readonly string[]).includes(id));
  if (!pair) return null;
  return pair[0] === id ? pair[1] : pair[0];
}

/** Adds the item to the end, or in the place of its other version. */
export function withItem(items: ToolbarItem2[], id: PluginId): ToolbarItem2[] {
  const variants: readonly string[] = TOOLBAR_VARIANTS.find((ids) => (ids as readonly string[]).includes(id)) ?? [];
  const index = items.findIndex((item) => typeof item === "string" && variants.includes(item));
  return index < 0 ? [...items, id] : items.with(index, id);
}

/** Replaces `fromId` with `toId` inside the zone where it currently lives. */
export function replaceVariantInToolbar(toolbar: ToolbarState, fromId: string, toId: PluginId): ToolbarState {
  const replace = (list: ToolbarItem2[]) => list.map((item) => (toolbarItemId(item) === fromId ? toId : item));
  return {
    ...toolbar,
    left: replace(toolbar.left),
    center: replace(toolbar.center),
    right: replace(toolbar.right),
  };
}

/**
 * Adds a plugin to the toolbar, or replaces its sibling variant in place if present.
 * Returns whether it replaced another item.
 */
export function addPluginToToolbar(
  toolbar: ToolbarState,
  id: PluginId,
  zone: ToolbarZone = "right",
): { state: ToolbarState; replaced: boolean } {
  const all = [...toolbar.left, ...toolbar.center, ...toolbar.right];
  if (all.some((item) => toolbarItemId(item) === id)) {
    return { state: toolbar, replaced: false };
  }

  const other = getOtherVariant(id);
  if (other && all.some((item) => toolbarItemId(item) === other)) {
    return { state: replaceVariantInToolbar(toolbar, other, id), replaced: true };
  }

  return {
    state: {
      ...toolbar,
      [zone]: [...toolbar[zone], id],
    },
    replaced: false,
  };
}

export function removeItemFromToolbar(toolbar: ToolbarState, id: string): ToolbarState {
  const keep = (list: ToolbarItem2[]) => list.filter((item) => toolbarItemId(item) !== id);
  return {
    ...toolbar,
    left: keep(toolbar.left),
    center: keep(toolbar.center),
    right: keep(toolbar.right),
  };
}

const DEFAULT_BASE_ITEM: ToolbarItem = {
  id: "-",
  scopes: [],
  template: 'return ""',
  render: null,
  canvasSize: null,
  tooltip: null,
  badge: null,
  remoteData: {},
  style: {},
  onClick: null,
  onWheelUp: null,
  onWheelDown: null,
};

export function defaultToolbarState(): ToolbarState {
  return {
    isReorderDisabled: false,
    left: [
      "@seelen/tb-user-menu" as PluginId,
      {
        ...DEFAULT_BASE_ITEM,
        id: crypto.randomUUID(),
        template: 'return "|"',
      },
      "@default/focused-app" as PluginId,
      {
        ...DEFAULT_BASE_ITEM,
        id: crypto.randomUUID(),
        scopes: ["FocusedApp"],
        template: 'return focusedApp.title ? "-" : ""',
      },
      "@default/focused-app-title" as PluginId,
    ],
    center: ["@seelen/tb-calendar-popup" as PluginId],
    right: [
      "@seelen/tb-system-tray" as PluginId,
      "@seelen/tb-keyboard-selector" as PluginId,
      "@seelen/tb-bluetooth-popup" as PluginId,
      "@seelen/tb-network-popup" as PluginId,
      "@seelen/tb-media-popup" as PluginId,
      "@default/power" as PluginId,
      "@seelen/tb-notifications" as PluginId,
      "@seelen/tb-quick-settings" as PluginId,
    ],
  };
}
