import { Widget } from "@seelen-ui/lib";
import type { ContextMenu, ContextMenuCallbackPayload, ContextMenuItem } from "@seelen-ui/lib/types";
import { getOtherVariant, isCompactVariant } from "libs/ui/toolbarVariants.ts";
import { toolbarActions } from "./state/items.svelte.ts";

const identifier = crypto.randomUUID();
const onItemMenuClick = "fancy-toolbar::item_menu_click";

Widget.self.webview.listen<ContextMenuCallbackPayload>(onItemMenuClick, ({ payload }) => {
  const { key, meta: itemId } = payload;
  if (typeof itemId !== "string") return;

  if (key === "switch-variant") {
    const other = getOtherVariant(itemId);
    if (other) toolbarActions.addItem(other);
  } else if (key === "remove") {
    toolbarActions.removeItem(itemId);
  }
});

export function getMenuForItem(t: (key: string) => string, itemId: string): ContextMenu {
  const other = getOtherVariant(itemId);
  const items: ContextMenuItem[] = [];

  if (other) {
    items.push({
      type: "Item",
      key: "switch-variant",
      label: t(isCompactVariant(itemId) ? "context_menu.use_full" : "context_menu.use_compact"),
      icon: isCompactVariant(itemId) ? "LuMaximize2" : "LuMinimize2",
      callbackEvent: onItemMenuClick,
    });
  }

  items.push({
    type: "Item",
    key: "remove",
    label: t("context_menu.remove"),
    icon: "CgExtensionRemove",
    callbackEvent: onItemMenuClick,
  });

  return {
    identifier,
    meta: itemId,
    items,
  };
}
