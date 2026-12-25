import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
import type {
  ContextMenu,
  ContextMenuCallbackPayload,
  ContextMenuItem,
  FancyToolbarSide,
  WidgetId,
} from "@seelen-ui/lib/types";
import { getOtherVariant, isCompactVariant } from "libs/ui/toolbarVariants.ts";
import type { BarItemHost } from "libs/ui/svelte/components/BarItem";
import { fromStore } from "svelte/store";
import { locale, t } from "./i18n/index.ts";
import { triggerWidget } from "./pluginEval.svelte.ts";
import { settingsState } from "./state/settings.svelte.ts";
import { statusToolbarActions } from "./state/statusItems.svelte.ts";
import { buildOpenStatusSettingsItem, buildStatusModulesSubmenu, registerStatusParentMenuId } from "./statusMenu.ts";

/** Where the texts of the toolbar are placed, between the ones of the dock. */
export const TOOLBAR_MESSAGES = "toolbar";

const ITEM_MENU_ID = crypto.randomUUID();
const ITEM_MENU_EVENT = "weg::status_item_menu_click";
registerStatusParentMenuId(ITEM_MENU_ID);

const translate = fromStore(t);

Widget.self.webview.listen<ContextMenuCallbackPayload>(ITEM_MENU_EVENT, ({ payload }) => {
  const { key, meta: itemId } = payload;
  if (typeof itemId !== "string") return;

  if (key === "switch-variant") {
    const other = getOtherVariant(itemId);
    if (other) statusToolbarActions.switchVariant(itemId, other);
  } else if (key === "remove") {
    statusToolbarActions.removeItem(itemId);
  }
});

function buildStatusItemMenu(itemId: string): ContextMenu {
  const current = translate.current;
  const other = getOtherVariant(itemId);
  const items: ContextMenuItem[] = [];

  if (other) {
    items.push({
      type: "Item",
      key: "switch-variant",
      label: current(isCompactVariant(itemId) ? "status_menu.use_full" : "status_menu.use_compact"),
      icon: isCompactVariant(itemId) ? "LuMaximize2" : "LuMinimize2",
      callbackEvent: ITEM_MENU_EVENT,
    });
  }

  items.push(
    {
      type: "Item",
      key: "remove",
      label: current("context_menu.remove_module"),
      icon: "CgExtensionRemove",
      callbackEvent: ITEM_MENU_EVENT,
    },
    { type: "Separator" },
    buildStatusModulesSubmenu(current, locale.value),
    buildOpenStatusSettingsItem(current),
  );

  return {
    identifier: ITEM_MENU_ID,
    meta: itemId,
    items,
  };
}

/** The dock showing the items of the toolbar. */
export const statusItemHost: BarItemHost = {
  get position() {
    // the only bar of the screen is always horizontal
    return `${settingsState.position}` as FancyToolbarSide;
  },
  get popupAlignY() {
    return settingsState.popupAlignY;
  },
  get tooltipY() {
    return settingsState.tooltipOrigin.y;
  },
  get userSourceName() {
    return settingsState.allByWidget["@seelen/user-menu" as WidgetId]?.displayNameSource as string | undefined;
  },
  get t() {
    const current = translate.current;
    return (key: string, vars?: Record<string, string>) => current(`${TOOLBAR_MESSAGES}.${key}`, vars);
  },
  triggerWidget,
  openItemMenu(itemId: string) {
    invoke(SeelenCommand.TriggerContextMenu, {
      menu: {
        ...buildStatusItemMenu(itemId),
        alignX: settingsState.popupAlignX,
        alignY: settingsState.popupAlignY,
      },
      forwardTo: null,
    });
  },
};
