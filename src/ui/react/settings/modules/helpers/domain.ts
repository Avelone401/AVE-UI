import type { DiscordStatus, DiscordVoice, HelperProgram, StartMenuItem } from "@seelen-ui/lib/types";

/** A program that AVE UI knows how to use, so the user doesn't have to search for its arguments. */
export interface KnownProgram {
  name: string;
  /** Names of its executables. */
  files: string[];
  site: string;
  /** Key of the text that says what it is for. */
  description: string;
  actions: KnownAction[];
}

export interface KnownAction {
  /** Key of the text of the menu, the name of the program is added to it. */
  label: string;
  args: string;
}

/** The arguments are the ones on the documentation (or on the code) of each program. */
export const KNOWN_PROGRAMS: KnownProgram[] = [
  {
    name: "Mem Reduct",
    files: ["memreduct.exe"],
    site: "https://github.com/henrypp/memreduct",
    description: "helpers.known.memory",
    // it asks for the administrator rights by itself, and it can be configured to don't ask again
    actions: [
      { label: "helpers.actions.open", args: "" },
      { label: "helpers.actions.free_memory", args: "-clean" },
    ],
  },
  {
    name: "WizTree",
    files: ["WizTree64.exe", "WizTree.exe"],
    site: "https://diskanalyzer.com",
    description: "helpers.known.disk",
    actions: [{ label: "helpers.actions.open", args: "" }],
  },
  {
    name: "Everything",
    files: ["Everything.exe", "Everything64.exe"],
    site: "https://www.voidtools.com",
    description: "helpers.known.search",
    actions: [{ label: "helpers.actions.open", args: "" }],
  },
  {
    name: "ShareX",
    files: ["ShareX.exe"],
    site: "https://getsharex.com",
    description: "helpers.known.screenshot",
    actions: [
      { label: "helpers.actions.open", args: "" },
      { label: "helpers.actions.capture_region", args: "-RectangleRegion" },
    ],
  },
  {
    name: "Twinkle Tray",
    files: ["Twinkle Tray.exe"],
    site: "https://twinkletray.com",
    description: "helpers.known.brightness",
    // these ones only work while the program is running
    actions: [
      { label: "helpers.actions.open", args: "" },
      { label: "helpers.actions.brightness_up", args: "--All --Offset=20 --Overlay" },
      { label: "helpers.actions.brightness_down", args: "--All --Offset=-20 --Overlay" },
    ],
  },
  {
    name: "Bulk Crap Uninstaller",
    files: ["BCUninstaller.exe"],
    site: "https://www.bcuninstaller.com",
    description: "helpers.known.uninstall",
    actions: [{ label: "helpers.actions.open", args: "" }],
  },
];

/** Path of the program if it is on the start menu. */
export function findInstalled(program: KnownProgram, items: StartMenuItem[]): string | null {
  const files = program.files.map((file) => file.toLowerCase());
  for (const { path, target } of items) {
    const executable = target ?? path;
    if (files.includes(fileOf(executable).toLowerCase())) return executable;
  }
  return null;
}

export function createProgram(from: Pick<HelperProgram, "path"> & Partial<HelperProgram>): HelperProgram {
  return { id: crypto.randomUUID(), name: nameOf(from.path), args: "", elevated: false, ...from };
}

export function isAdded(programs: HelperProgram[], path: string, args: string): boolean {
  return programs.some((program) => program.path.toLowerCase() === path.toLowerCase() && program.args === args);
}

export function nameOf(path: string): string {
  return fileOf(path).replace(/\.[^.]+$/, "");
}

function fileOf(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/** Where the user registers the application that connects with Discord. */
export const DISCORD_SITE = "https://discord.com/developers/applications";

export function toApplicationId(text: string): string {
  return text.replace(/\D/g, "");
}

/** The key of the text that explains the state, and the reason that it shows. */
export function describeDiscord(
  { status, error }: Pick<DiscordVoice, "status" | "error">,
): { text: string; reason: string } {
  const states: Record<DiscordStatus, string> = {
    NoApplication: error ? "unknown_application" : "no_application",
    NoPermission: error ? "refused" : "no_permission",
    AskingPermission: "asking",
    Closed: "closed",
    Connected: "connected",
  };
  return { text: `helpers.discord.states.${states[status]}`, reason: error ?? "" };
}
