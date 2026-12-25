import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { Alignment, FancyToolbarSide, type WidgetId } from "@seelen-ui/lib/types";
import { toPhysicalPixels } from "libs/ui/react/utils/index.ts";
import type { BarItemHost } from "libs/ui/svelte/components/BarItem";
import { fromStore } from "svelte/store";
import { t } from "./i18n/index.ts";
import { getMenuForItem } from "./itemMenu.ts";
import { settingsState } from "./state/settings.svelte.ts";

const translate = fromStore(t);

export const itemHost: BarItemHost = {
  get position() {
    return settingsState.position;
  },
  get popupAlignY() {
    return settingsState.popupAlignY;
  },
  get tooltipY() {
    return settingsState.tooltipY;
  },
  get userSourceName() {
    return settingsState.allByWidget["@seelen/user-menu" as WidgetId]?.displayNameSource as string | undefined;
  },
  get t() {
    return translate.current;
  },
  triggerWidget,
  openItemMenu(itemId) {
    invoke(SeelenCommand.TriggerContextMenu, {
      menu: {
        ...getMenuForItem(translate.current, itemId),
        alignX: Alignment.Center,
        alignY: settingsState.popupAlignY,
      },
      forwardTo: null,
    });
  },
};

function triggerWidget(widgetId: WidgetId, itemId: string): void {
  if (typeof widgetId !== "string") {
    return;
  }

  const { left: windowX, top: windowY } = settingsState.widgetRect;

  const element = document.getElementById(itemId);
  if (!element) {
    console.error(`Element with id ${itemId} not found`);
    return;
  }

  const domRect = element.getBoundingClientRect();
  const x = windowX + toPhysicalPixels(domRect.left + domRect.width / 2);

  const rootRect = document.getElementById("root")!.getBoundingClientRect();
  const isTopPosition = settingsState.position === FancyToolbarSide.Top;

  const y = isTopPosition ? windowY + toPhysicalPixels(rootRect.bottom) : windowY + toPhysicalPixels(rootRect.top);

  invoke(SeelenCommand.TriggerWidget, {
    payload: {
      id: widgetId,
      desiredPosition: { x, y },
      alignX: Alignment.Center,
      alignY: isTopPosition ? Alignment.Start : Alignment.End,
    },
  });
}
