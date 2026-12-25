import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
import type {
  ContextMenu,
  ContextMenuCallbackPayload,
  ContextMenuItem,
  PluginId,
  WidgetId,
} from "@seelen-ui/lib/types";
import { getResourceText } from "libs/ui/react/utils/index.ts";
import { toolbarItemId } from "libs/ui/toolbarVariants.ts";
import { settingsState } from "./state/settings.svelte.ts";
import { ensureStatusToolbarLoaded, statusToolbarActions, statusToolbarState } from "./state/statusItems.svelte.ts";

export const STATUS_BAR_MENU_ID = crypto.randomUUID();
export const STATUS_SUBMENU_ID = crypto.randomUUID();

const STATUS_SUBMENU_EVENT = "weg::toggle_status_plugin";
const STATUS_RESTORE_EVENT = "weg::restore_status_items";
const STATUS_OPEN_SETTINGS_EVENT = "weg::open_status_settings";

const parentMenuIds = new Set<string>([STATUS_BAR_MENU_ID]);
let listenersReady = false;

export function registerStatusParentMenuId(id: string): void {
  parentMenuIds.add(id);
}

export function closeStatusMenus(): void {
  for (const instanceId of [STATUS_SUBMENU_ID, ...parentMenuIds]) {
    invoke(SeelenCommand.DismissWidget, { id: "@seelen/context-menu" as WidgetId, instanceId });
  }
}

export function ensureStatusMenuListeners(): void {
  if (listenersReady) return;
  listenersReady = true;

  Widget.self.webview.listen<ContextMenuCallbackPayload>(STATUS_SUBMENU_EVENT, ({ payload }) => {
    const { key, checked } = payload;
    // When switching between full/compact variants, dismiss so the old checkmark doesn't linger.
    if (statusToolbarActions.togglePlugin(key as PluginId, !!checked)) {
      closeStatusMenus();
    }
  });

  Widget.self.webview.listen<ContextMenuCallbackPayload>(STATUS_RESTORE_EVENT, () => {
    statusToolbarActions.restoreDefault();
    closeStatusMenus();
  });

  Widget.self.webview.listen<ContextMenuCallbackPayload>(STATUS_OPEN_SETTINGS_EVENT, () => {
    closeStatusMenus();
    invoke(SeelenCommand.TriggerWidget, {
      payload: {
        id: "@seelen/settings" as WidgetId,
        customArgs: { route: "/widget?id=%40seelen%2Ffancy-toolbar" },
      },
    });
  });
}

export function buildStatusModulesSubmenu(t: (key: string) => string, language: string): ContextMenuItem {
  ensureStatusMenuListeners();
  ensureStatusToolbarLoaded();

  const tb = statusToolbarState.toolbar;
  const activeIds = new Set(
    tb ? [...tb.left, ...tb.center, ...tb.right].map(toolbarItemId) : [],
  );

  const items: ContextMenuItem[] = [
    {
      type: "Item",
      key: "restore-status",
      icon: "TbRestore",
      label: t("taskbar_menu.restore_status"),
      callbackEvent: STATUS_RESTORE_EVENT,
    },
    { type: "Separator" },
    ...statusToolbarState.plugins
      .map<Extract<ContextMenuItem, { type: "Item" }>>((plugin) => ({
        type: "Item",
        key: plugin.id,
        label: getResourceText(plugin.metadata.displayName, language),
        icon: plugin.icon,
        callbackEvent: STATUS_SUBMENU_EVENT,
        checked: activeIds.has(plugin.id),
      }))
      .toSorted((p1, p2) => p1.label.localeCompare(p2.label)),
  ];

  return {
    type: "Submenu",
    icon: "LuSlidersHorizontal",
    label: t("taskbar_menu.status_modules"),
    identifier: STATUS_SUBMENU_ID,
    items,
  };
}

export function buildOpenStatusSettingsItem(t: (key: string) => string): ContextMenuItem {
  ensureStatusMenuListeners();
  return {
    type: "Item",
    key: "open-status-settings",
    icon: "RiSettings4Fill",
    label: t("status_menu.edit_items"),
    callbackEvent: STATUS_OPEN_SETTINGS_EVENT,
  };
}

export function openStatusAreaMenu(t: (key: string) => string, language: string): void {
  const menu: ContextMenu = {
    identifier: STATUS_BAR_MENU_ID,
    items: [
      buildStatusModulesSubmenu(t, language),
      buildOpenStatusSettingsItem(t),
    ],
    alignX: settingsState.popupAlignX,
    alignY: settingsState.popupAlignY,
  };
  invoke(SeelenCommand.TriggerContextMenu, { menu, forwardTo: null });
}
