import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
import type { ContextMenuCallbackPayload, ContextMenuItem, HelperProgram, WidgetId } from "@seelen-ui/lib/types";
import { getHelpersMenu, getHelpersMenuAction, getLaunch } from "libs/ui/helperPrograms.ts";

const MENU_ID = crypto.randomUUID();
const MENU_EVENT = "helpers::menu_click";

/** To be called once by each bar that has the menu. */
export function listenHelpersMenu(getPrograms: () => HelperProgram[]) {
  Widget.self.webview.listen<ContextMenuCallbackPayload>(MENU_EVENT, ({ payload }) => {
    const action = getHelpersMenuAction(payload.key, getPrograms());
    switch (action?.type) {
      case "FreeMemory":
        invoke(SeelenCommand.FreeSystemMemory);
        break;
      case "Launch":
        invoke(SeelenCommand.Run, getLaunch(action.program));
        break;
      case "Manage":
        invoke(SeelenCommand.TriggerWidget, {
          payload: { id: "@seelen/settings" as WidgetId, customArgs: { route: "/helpers" } },
        });
        break;
    }
  });
}

export function buildHelpersMenu(programs: HelperProgram[], t: (key: string) => string): ContextMenuItem {
  const labels = {
    title: t("helpers.title"),
    freeMemory: t("helpers.free_memory"),
    manage: t("helpers.manage"),
  };
  return getHelpersMenu(programs, labels, MENU_ID, MENU_EVENT);
}
