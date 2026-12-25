import type { Settings } from "@seelen-ui/lib/types";

export const ACCENT_SOURCES = ["theme", "wallpaper", "custom"] as const;

/** Where the accent color of the themes comes from. */
export type AccentSource = (typeof ACCENT_SOURCES)[number];

const WALL = "@seelen/wallpaper-manager";

export function accentSourceOf(settings: Settings): AccentSource {
  if (settings.byWidget[WALL].useAccentColor) {
    return "wallpaper";
  }
  return settings.themesFollowAccent ? "custom" : "theme";
}

export function withAccentSource(settings: Settings, source: AccentSource): Settings {
  return {
    ...settings,
    themesFollowAccent: source !== "theme",
    byWidget: {
      ...settings.byWidget,
      [WALL]: { ...settings.byWidget[WALL], useAccentColor: source === "wallpaper" },
    },
  };
}
