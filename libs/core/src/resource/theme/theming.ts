import { UIColors } from "../../system_state/ui_colors.ts";
import { RuntimeStyleSheet } from "../../utils/DOM.ts";
import { Settings } from "../../state/settings/mod.ts";
import { lookAccent } from "./look_accent.ts";
import { ThemeList } from "./mod.ts";
import { registerPerformanceStyles } from "../widget/performance.ts";

/** Id of the style element with the accent color that replaces the one of the look. */
const LOOK_ACCENT_STYLES = "@runtime/look-accent";

/**
 * This will apply the active themes for this widget, and automatically update
 * when the themes or settings change. Also will add the systehm ui colors to the document.
 */
export async function startThemingTool(): Promise<void> {
  let settings = await Settings.getAsync();
  let themes = await ThemeList.getAsync();
  let colors = await UIColors.getAsync();

  const applyThemes = (): void => {
    themes.applyToDocument(settings.activeThemes, settings.byTheme);
    applyAccentToLook(settings, colors);
  };

  await ThemeList.onChange((newThemes) => {
    themes = newThemes;
    applyThemes();
  });

  await Settings.onChange((newSettings) => {
    settings = newSettings;
    applyThemes();
  });

  registerPerformanceStyles();
  startDateCssVariables();

  colors.setAsCssVariables();
  await UIColors.onChange((newColors) => {
    colors = newColors;
    colors.setAsCssVariables();
    applyAccentToLook(settings, colors);
  });

  applyThemes();
}

/** The AVE looks have their own accent color, it's replaced if the user prefers another one. */
function applyAccentToLook(settings: Settings, { inner: { accent } }: UIColors): void {
  // the previous one has to be gone before the colors of the look are read
  const styleSheet = new RuntimeStyleSheet(LOOK_ACCENT_STYLES);
  styleSheet.applyToDocument();

  if (!settings.themesFollowAccent && !settings.byWidget["@seelen/wallpaper-manager"].useAccentColor) {
    return;
  }

  const look = getComputedStyle(document.documentElement);
  const variables = lookAccent([accent.r, accent.g, accent.b], (name) => look.getPropertyValue(`--ave-${name}`));
  if (variables) {
    for (const [name, value] of Object.entries(variables)) {
      styleSheet.addVariable(`--ave-${name}`, value);
    }
    styleSheet.applyToDocument();
  }
}

function startDateCssVariables(): void {
  // Set initial values immediately
  updateDateCssVariables();
  // Update every minute (60000ms) to avoid overhead from seconds
  setInterval(updateDateCssVariables, 60000);
}

function updateDateCssVariables(): void {
  const now = new Date();
  const locale = navigator.language;

  // Time values
  const hour = now.getHours(); // 0-23
  const minute = now.getMinutes(); // 0-59

  // Date name values using Intl API
  const dayName = new Intl.DateTimeFormat(locale, { weekday: "long" }).format(now);
  const monthName = new Intl.DateTimeFormat(locale, { month: "long" }).format(now);

  // Date numeric values
  const dayOfMonth = now.getDate(); // 1-31
  const monthNumber = now.getMonth() + 1; // 1-12
  const year = now.getFullYear(); // 2025, etc.

  const styleSheet = new RuntimeStyleSheet("@runtime/date-variables");

  // Time variables
  styleSheet.addVariable("--date-hour", String(hour));
  styleSheet.addVariable("--date-minute", String(minute));

  // Date name variables (localized)
  styleSheet.addVariable("--date-day-name", dayName);
  styleSheet.addVariable("--date-month-name", monthName);

  // Date numeric variables
  styleSheet.addVariable("--date-day", String(dayOfMonth));
  styleSheet.addVariable("--date-month", String(monthNumber));
  styleSheet.addVariable("--date-year", String(year));

  styleSheet.applyToDocument();
}
