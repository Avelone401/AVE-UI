import type { ContextMenuItem, HelperProgram } from "@seelen-ui/lib/types";

const FREE_MEMORY_KEY = "free-memory";
const MANAGE_KEY = "manage";

interface Labels {
  title: string;
  freeMemory: string;
  manage: string;
}

export type HelpersMenuAction =
  | { type: "FreeMemory" }
  | { type: "Manage" }
  | { type: "Launch"; program: HelperProgram };

/** Submenu for the bars: the tools of AVE UI and the programs that the user added. */
export function getHelpersMenu(
  programs: HelperProgram[],
  labels: Labels,
  identifier: string,
  callbackEvent: string,
): ContextMenuItem {
  const items: ContextMenuItem[] = [
    { type: "Item", key: FREE_MEMORY_KEY, icon: "FaMemory", label: labels.freeMemory, callbackEvent },
    { type: "Separator" },
  ];
  if (programs.length) {
    items.push(
      ...programs.map<ContextMenuItem>(({ id, name }) => ({
        type: "Item",
        key: id,
        icon: "LuPlay",
        label: name,
        callbackEvent,
      })),
      { type: "Separator" },
    );
  }
  items.push({ type: "Item", key: MANAGE_KEY, icon: "RiSettings4Fill", label: labels.manage, callbackEvent });

  return { type: "Submenu", icon: "LuWrench", label: labels.title, identifier, items };
}

/** What the clicked item does, `null` if its program was removed meanwhile. */
export function getHelpersMenuAction(key: string, programs: HelperProgram[]): HelpersMenuAction | null {
  if (key === FREE_MEMORY_KEY) return { type: "FreeMemory" };
  if (key === MANAGE_KEY) return { type: "Manage" };
  const program = programs.find(({ id }) => id === key);
  return program ? { type: "Launch", program } : null;
}

/** Arguments of `SeelenCommand.Run`. */
export function getLaunch({ path, args, elevated }: HelperProgram) {
  // a shortcut already has its own folder
  const folder = /\.lnk$/i.test(path) ? null : path.match(/^(.*)[\\/]/)?.[1];
  return {
    program: path,
    args: args.trim() || null,
    workingDir: folder?.endsWith(":") ? `${folder}\\` : (folder || null),
    elevated,
  };
}
