import type { WidgetId } from "@seelen-ui/lib/types";
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { evalSanboxed, type SanboxedEval } from "libs/ui/svelte/utils/sandbox.ts";
import type { BarItemHost } from "../host.ts";

const ALLOWED_COMMANDS = [
  SeelenCommand.SwitchWorkspace,
  SeelenCommand.SetVolumeLevel,
  SeelenCommand.OpenFile,
  SeelenCommand.MediaPrev,
  SeelenCommand.MediaNext,
  SeelenCommand.MediaTogglePlayPause,
  SeelenCommand.SendSystemTrayIconAction,
  SeelenCommand.FreeSystemMemory,
  SeelenCommand.DiscordConnect,
  SeelenCommand.DiscordToggleMute,
  SeelenCommand.DiscordToggleDeafen,
];

const ActionsScope = {
  SeelenCommand,
  invoke(command: SeelenCommand, args?: any) {
    if (!ALLOWED_COMMANDS.includes(command)) {
      console.warn(`Trying to execute command that is not allowed: "${command}"`);
      return;
    }
    (invoke as any)(command, args);
  },
  open(path: string) {
    invoke(SeelenCommand.OpenFile, { path });
  },
  // trigger is added on other step but is present too
};

export function evalActionSanboxed(
  host: BarItemHost,
  parentItemId: string,
  executor: SanboxedEval | null,
  scope: Record<string, any>,
) {
  evalSanboxed(executor, {
    ...scope,
    ...ActionsScope,
    trigger(widgetId: WidgetId) {
      host.triggerWidget(widgetId, parentItemId);
    },
  });
}
