import { HideMode, SeelenWegMode, type SeelenWegSettings, SeelenWegSide, type Settings } from "@seelen-ui/lib/types";

type DockSettings = Pick<
  SeelenWegSettings,
  "hideMode" | "margin" | "mode" | "padding" | "position" | "replaceToolbar"
>;

type DockLayout = Pick<SeelenWegSettings, "hideMode" | "margin" | "mode" | "padding">;

/** The dock is the only bar of the screen. The items of the toolbar are only made for horizontal bars. */
export function isSingleBar({ position, replaceToolbar }: Pick<DockSettings, "position" | "replaceToolbar">): boolean {
  return replaceToolbar && (position === SeelenWegSide.Top || position === SeelenWegSide.Bottom);
}

/**
 * What the dock uses in place of the values of the user while it is the only bar of the screen.
 *
 * note: on update of the size check `SeelenWegSettings::total_size` in Rust, both should give the same.
 */
export function getDockLayout(settings: DockSettings): DockLayout {
  const { hideMode, margin, mode, padding } = settings;
  if (!isSingleBar(settings)) {
    return { hideMode, margin, mode, padding };
  }
  return {
    // it has the clock and the volume, so it has to stay visible and the windows end where it starts
    hideMode: hideMode === HideMode.OnOverlap ? HideMode.Never : hideMode,
    margin: 0,
    mode: SeelenWegMode.FullWidth,
    padding: Math.floor(padding / 2),
  };
}

export function isDockOnMonitor(settings: Settings, monitorId: string): boolean {
  return isEnabledOnMonitor(settings, "@seelen/weg", monitorId);
}

/** Same rule as `Settings::is_widget_enabled_on_monitor` in Rust. */
export function isToolbarOnMonitor(settings: Settings, monitorId: string): boolean {
  const isReplaced = isSingleBar(settings.byWidget["@seelen/weg"]) && isDockOnMonitor(settings, monitorId);
  return !isReplaced && isEnabledOnMonitor(settings, "@seelen/fancy-toolbar", monitorId);
}

function isEnabledOnMonitor(
  settings: Settings,
  widgetId: "@seelen/weg" | "@seelen/fancy-toolbar",
  monitorId: string,
): boolean {
  const byWidget = settings.monitorsV3[monitorId]?.byWidget as Record<string, { enabled?: boolean }> | undefined;
  return settings.byWidget[widgetId].enabled && byWidget?.[widgetId]?.enabled !== false;
}
