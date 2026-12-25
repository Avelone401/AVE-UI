import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
import { dialog } from "@seelen-ui/lib/tauri";
import {
  type ContextMenu,
  type ContextMenuCallbackPayload,
  type ContextMenuItem,
  HideMode,
  type PluginId,
  type WidgetId,
} from "@seelen-ui/lib/types";
import { getResourceText } from "libs/ui/react/utils/index.ts";
import { buildHelpersMenu, listenHelpersMenu } from "libs/ui/svelte/utils/helperPrograms.ts";
import { locale } from "./i18n/index.ts";
import { dockState, dockStateActions } from "./state/items.svelte.ts";
import { isHorizontalDock, settingsState } from "./state/settings.svelte.ts";
import { gameMode, plugins, settings } from "./state/getters.svelte.ts";
import { buildOpenStatusSettingsItem, buildStatusModulesSubmenu, registerStatusParentMenuId } from "./statusMenu.ts";

const MENU_ID = crypto.randomUUID();
const PLUGINS_SUBMENU_ID = crypto.randomUUID();
const HIDE_MODE_SUBMENU_ID = crypto.randomUUID();
registerStatusParentMenuId(MENU_ID);

const MENU_EVENT = "weg::bar_menu_click";
const PLUGINS_SUBMENU_EVENT = "weg::toggle_plugin";
const HIDE_MODE_SUBMENU_EVENT = "weg::set_hide_mode";

let _t: (key: string) => string = (key) => key;

async function handleBarMenuClick({ key, checked, value }: ContextMenuCallbackPayload) {
  switch (key) {
    case "add-separator":
      dockStateActions.addSeparatorNear(value as { x: number; y: number });
      break;
    case "toggle-media-module":
      if (checked) {
        dockStateActions.addMediaModule();
      } else {
        dockStateActions.removeMediaModule();
      }

      break;
    case "reorder":
      dockState.state = {
        ...dockState.state,
        isReorderDisabled: !dockState.isReorderDisabled,
      };
      break;
    case "hide":
      invoke(SeelenCommand.WegSetBehavior, { hidden: true });
      break;
    case "single-bar":
      invoke(SeelenCommand.WegSetBehavior, { replaceToolbar: value as boolean });
      break;
    case "game-mode":
      invoke(SeelenCommand.StateSetGameMode, { enabled: Boolean(checked) });
      break;
    case "task_manager":
      invoke(SeelenCommand.OpenFile, { path: "Taskmgr.exe" });
      break;
    case "settings":
      invoke(SeelenCommand.TriggerWidget, {
        payload: { id: "@seelen/settings" as WidgetId },
      });
      break;
    case "add-item": {
      const files = await dialog.open({
        title: _t("taskbar_menu.add_file"),
        multiple: true,
        filters: [
          { name: "lnk", extensions: ["lnk"] },
          { name: "*", extensions: ["*"] },
        ],
      });
      for (const path of files || []) {
        await invoke(SeelenCommand.WegPinItem, { path });
      }
      break;
    }
  }
}

Widget.self.webview.listen<ContextMenuCallbackPayload>(MENU_EVENT, ({ payload }) => {
  handleBarMenuClick(payload);
});

Widget.self.webview.listen<ContextMenuCallbackPayload>(PLUGINS_SUBMENU_EVENT, ({ payload }) => {
  const { key, checked } = payload;
  if (checked) {
    dockStateActions.addPlugin(key as PluginId);
  } else {
    dockStateActions.removePlugin(key as PluginId);
  }
});

Widget.self.webview.listen<ContextMenuCallbackPayload>(HIDE_MODE_SUBMENU_EVENT, ({ payload }) => {
  invoke(SeelenCommand.WegSetBehavior, { hideMode: payload.key as HideMode });
});

listenHelpersMenu(() => settings.value.helperPrograms);

export function getSeelenWegMenu(
  t: (key: string) => string,
  cursor: { x: number; y: number },
): ContextMenu {
  _t = t;
  const { isReorderDisabled } = dockState;
  const language = locale.value;

  function isPluginAdded(id: PluginId): boolean {
    return dockState.items.some((item) => item.type === "Plugin" && item.plugin === id);
  }

  const pluginList = [
    {
      type: "Item",
      key: "toggle-media-module",
      icon: "PiMusicNotesPlusFill",
      label: t("taskbar_menu.media"),
      callbackEvent: MENU_EVENT,
      checked: dockState.items.some((i) => i.type === "Media"),
    },
    ...plugins.value.map((plugin) => ({
      type: "Item",
      key: plugin.id,
      label: getResourceText(plugin.metadata.displayName, language),
      icon: plugin.icon,
      callbackEvent: PLUGINS_SUBMENU_EVENT,
      checked: isPluginAdded(plugin.id),
    })),
  ].toSorted((p1, p2) => p1.label.localeCompare(p2.label)) as ContextMenuItem[];

  return {
    identifier: MENU_ID,
    items: [
      {
        type: "Submenu",
        icon: "CgExtensionAdd",
        label: t("taskbar_menu.modules"),
        identifier: PLUGINS_SUBMENU_ID,
        items: pluginList,
      },
      ...getStatusModulesSubmenu(t, language),
      { type: "Separator" },
      {
        type: "Item",
        key: "add-item",
        icon: "RiFileAddLine",
        label: t("taskbar_menu.add_file"),
        callbackEvent: MENU_EVENT,
      },
      {
        type: "Item",
        key: "add-separator",
        icon: isHorizontalDock() ? "LuSeparatorVertical" : "LuSeparatorHorizontal",
        label: t("taskbar_menu.add_separator"),
        value: cursor,
        callbackEvent: MENU_EVENT,
      },
      { type: "Separator" },
      {
        type: "Item",
        key: "hide",
        icon: "LuEyeOff",
        label: t("dock.hide"),
        callbackEvent: MENU_EVENT,
      },
      {
        type: "Submenu",
        icon: "LuTimer",
        label: t("dock.auto_hide"),
        identifier: HIDE_MODE_SUBMENU_ID,
        items: getHideModeItems(t),
      },
      ...getSingleBarItems(t),
      { type: "Separator" },
      {
        type: "Item",
        key: "game-mode",
        icon: "IoGameControllerOutline",
        label: t("taskbar_menu.game_mode"),
        callbackEvent: MENU_EVENT,
        checked: gameMode.value,
      },
      buildHelpersMenu(settings.value.helperPrograms, t),
      {
        type: "Item",
        key: "reorder",
        icon: isReorderDisabled ? "CgLockUnlock" : "CgLock",
        label: t(
          isReorderDisabled ? "context_menu.reorder_enable" : "context_menu.reorder_disable",
        ),
        callbackEvent: MENU_EVENT,
      },
      {
        type: "Item",
        key: "task_manager",
        icon: "PiChartLineFill",
        label: t("taskbar_menu.task_manager"),
        callbackEvent: MENU_EVENT,
      },
      {
        type: "Item",
        key: "settings",
        icon: "RiSettings4Fill",
        label: t("taskbar_menu.settings"),
        callbackEvent: MENU_EVENT,
      },
    ],
  };
}

function getHideModeItems(t: (key: string) => string): ContextMenuItem[] {
  // the only bar of the screen doesn't hide because of the windows, their space ends where it starts
  const modes = settingsState.isSingleBar
    ? [HideMode.Never, HideMode.Always]
    : [HideMode.Never, HideMode.OnOverlap, HideMode.Always];

  return modes.map((mode) => ({
    type: "Item",
    key: mode,
    icon: settingsState.hideMode === mode ? "LuCheck" : null,
    label: t(`dock.hide_mode.${mode}`),
    callbackEvent: HIDE_MODE_SUBMENU_EVENT,
  }));
}

function getStatusModulesSubmenu(t: (key: string) => string, language: string): ContextMenuItem[] {
  if (!settingsState.isSingleBar) return [];
  return [
    buildStatusModulesSubmenu(t, language),
    buildOpenStatusSettingsItem(t),
  ];
}

function getSingleBarItems(t: (key: string) => string): ContextMenuItem[] {
  if (!isHorizontalDock()) return [];

  const { isSingleBar } = settingsState;
  return [{
    type: "Item",
    key: "single-bar",
    value: !isSingleBar,
    icon: isSingleBar ? "LuPanelBottomDashed" : "LuPanelBottom",
    label: t(isSingleBar ? "dock.split_bars" : "dock.merge_bars"),
    callbackEvent: MENU_EVENT,
  }];
}
