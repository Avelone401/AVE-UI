import type { UserAppWindow } from "@seelen-ui/lib/types";

/** The desktop and the bars live in these programs, ending them would leave the user without both. */
const DESKTOP_PROGRAMS = ["explorer.exe", "ave-ui.exe"];
/** Owns the windows of all the UWP apps, so its id says nothing about which app a window is. */
const UWP_FRAMES_PROGRAM = "applicationframehost.exe";

/** One window of each program that can be ended, as all the windows of a program go away with it. */
export function getTasksToEnd<T extends Pick<UserAppWindow, "id" | "process">>(windows: T[]): T[] {
  const tasks = new Map<string | number, T>();
  for (const window of windows) {
    const program = window.process.path?.split(/[\\/]/).pop()?.toLowerCase() ?? "";
    const task = program === UWP_FRAMES_PROGRAM ? window.id : window.process.id;
    if (!DESKTOP_PROGRAMS.includes(program) && !tasks.has(task)) {
      tasks.set(task, window);
    }
  }
  return [...tasks.values()];
}
