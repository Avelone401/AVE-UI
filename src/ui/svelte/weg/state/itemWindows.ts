import type { Relaunch, UserAppWindow } from "@seelen-ui/lib/types";
import type { AppOrFileWegItem } from "../types.ts";

/** `app-1.0.9275`, `4.41.98` or `current`, the products with a year or a number on their name are others. */
const VERSION_FOLDER = /^(current|(app-)?\d+(\.\d+)+)$/;
/** The same but with a name of its own, as the `phoenix-2.0.102170` of Discord. */
const NAMED_VERSION_FOLDER = /^([a-z]+)-\d+(\.\d+)+$/;

/**
 * The program without the folder of its version. The apps that update themselves live in another
 * folder after each update, while what was pinned is an older one or the launcher next to them.
 */
function programOf(path: string): string {
  const parts = path.toLowerCase().split("\\");
  if (parts.length > 2) {
    const [app, folder, program] = parts.slice(-3) as [string, string, string];
    const name = NAMED_VERSION_FOLDER.exec(folder)?.[1];
    if (VERSION_FOLDER.test(folder) || (name && program === `${app}.exe`)) {
      parts.splice(-2, 1);
    } else if (name) {
      // different programs can be next to each other: `alpha-1.0` and `beta-1.0`
      parts.splice(-2, 1, name);
    }
  }
  return parts.join("\\");
}

/** Some apps are pinned by their updater: `Update.exe --processStart app.exe`. */
function startedByUpdater({ command, args }: Relaunch): string | null {
  const text = Array.isArray(args) ? args.map((arg) => `"${arg}"`).join(" ") : args ?? "";
  const match = /--processStart"?\s+(?:"([^"]+)"|(\S+))/i.exec(text);
  const program = match?.[1] ?? match?.[2];
  return program ? command.slice(0, command.lastIndexOf("\\") + 1) + program : null;
}

/**
 * A window with an app id only belongs to the item with that id, as programs like the browsers show
 * several apps. The others belong to the item of their program.
 *
 * on change of this function update src\background\widgets\weg\cli.rs too.
 */
export function getWindowsForItem(
  item: AppOrFileWegItem,
  windows: UserAppWindow[],
): UserAppWindow[] {
  const programs = [item.path, item.relaunch?.command, item.relaunch && startedByUpdater(item.relaunch)]
    .filter((path) => !!path)
    .map((path) => programOf(path!));

  return windows.filter((w) => {
    if (w.umid) {
      return item.umid === w.umid;
    }
    return !!w.process.path && programs.includes(programOf(w.process.path));
  });
}

/**
 * Ids of the icons that shouldn't be on the dock anymore: the ones that were there only because of
 * their windows, once these are closed or shown by another icon.
 */
export function getRedundantItems(items: AppOrFileWegItem[], windows: UserAppWindow[]): Set<string> {
  const shown = new Set(
    items.filter((item) => item.pinned).flatMap((item) => getWindowsForItem(item, windows).map((w) => w.id)),
  );

  const redundant = new Set<string>();
  for (const item of items.filter((item) => !item.pinned)) {
    const missing = getWindowsForItem(item, windows).filter((w) => !shown.has(w.id));
    if (missing.length === 0) {
      redundant.add(item.id);
    }
    missing.forEach((w) => shown.add(w.id));
  }
  return redundant;
}
