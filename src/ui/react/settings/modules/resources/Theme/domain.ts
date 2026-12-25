import type { Theme, ThemeId } from "@seelen-ui/lib/types";

export const DEFAULT_THEME = "@default/theme" as ThemeId;

type ThemeInfo = Pick<Theme, "id" | "sharedStyles">;

export function onlyInstalled(active: ThemeId[], themes: ThemeInfo[]): ThemeId[] {
  return active.filter((id) => themes.some((theme) => theme.id === id));
}

/**
 * Turns a theme on or off. The themes with shared styles change the look of everything, two of
 * them would get mixed, so turning one on turns the other one off. The rest can be combined.
 *
 * The default theme is the base of all the others, it's always active.
 */
export function toggleTheme(active: ThemeId[], id: ThemeId, themes: ThemeInfo[]): ThemeId[] {
  const installed = onlyInstalled(active, themes);
  if (id === DEFAULT_THEME) {
    return installed;
  }
  if (installed.includes(id)) {
    return installed.filter((x) => x !== id);
  }

  const isFullLook = (x: ThemeId) => x !== DEFAULT_THEME && !!themes.find((theme) => theme.id === x)?.sharedStyles;
  const kept = isFullLook(id) ? installed.filter((x) => !isFullLook(x)) : installed;
  return [...kept, id];
}
