import { signal } from "@preact/signals";
import { theme as antdTheme, type ThemeConfig } from "antd";

/** Colors of the active AVE look (`src/static/theme-kit/_ave.scss`), null if none is active. */
export type Look = Record<(typeof VARIABLES)[number], string> & { dark: boolean };

const VARIABLES = [
  "surface",
  "elevated",
  "border",
  "border-strong",
  "text",
  "text-secondary",
  "text-muted",
  "accent",
  "accent-hover",
  "accent-text",
  "on-accent",
  "mark",
  "progress",
  "button-text",
  "button-text-hover",
  "input",
  "sunken",
  "hover",
  "selected",
  "success",
  "warning",
  "danger",
  "on-danger",
  "round",
  "font",
] as const;

function readLook(): Look | null {
  const styles = getComputedStyle(document.documentElement);
  if (!styles.getPropertyValue("--ave-surface").trim()) {
    return null;
  }
  const values = VARIABLES.map((name) => [name, styles.getPropertyValue(`--ave-${name}`).trim()]);
  return { ...Object.fromEntries(values), dark: styles.colorScheme.includes("dark") };
}

export const look = signal<Look | null>(readLook());

// The themes are style elements that get replaced when the settings change, and the accent color
// that the user prefers is another one that gets rewritten (`theming.ts` of the library).
new MutationObserver((mutations) => {
  const changed = mutations.some(({ target, addedNodes, removedNodes }) =>
    (target instanceof HTMLStyleElement && target.id === "@runtime/look-accent") ||
    [...Array.from(addedNodes), ...Array.from(removedNodes)].some(
      (node) => node instanceof HTMLStyleElement && node.dataset.source === "theme",
    )
  );
  if (!changed) {
    return;
  }
  const next = readLook();
  if (JSON.stringify(next) !== JSON.stringify(look.peek())) {
    look.value = next;
  }
}).observe(document.head, { childList: true, subtree: true });

/** The components need real colors, they mix their own tones from them. */
export function componentsTheme(look: Look | null, isDarkMode: boolean, systemAccent: string): ThemeConfig {
  if (!look) {
    return {
      algorithm: isDarkMode ? antdTheme.darkAlgorithm : antdTheme.defaultAlgorithm,
      token: { colorPrimary: systemAccent },
      // the accent is light on the dark mode and dark on the light one
      components: { Button: { primaryColor: isDarkMode ? "#1f1f1f" : "#ffffff" } },
    };
  }

  return {
    algorithm: look.dark ? antdTheme.darkAlgorithm : antdTheme.defaultAlgorithm,
    token: {
      colorBgBase: look.surface,
      colorBgLayout: look.surface,
      colorBgContainer: look.input,
      colorBgElevated: look.elevated,

      colorTextBase: look.text,
      colorText: look.text,
      colorTextSecondary: look["text-secondary"],
      colorTextTertiary: look["text-muted"],
      colorTextDescription: look["text-muted"],
      colorTextPlaceholder: look["text-muted"],
      colorTextDisabled: look["text-muted"],
      colorIcon: look["text-secondary"],

      colorBorder: look["border-strong"],
      colorBorderSecondary: look.border,

      colorPrimary: look.accent,
      colorPrimaryHover: look["accent-hover"],
      colorPrimaryActive: look["accent-hover"],
      colorLink: look["accent-text"],
      colorLinkHover: look["accent-text"],
      colorInfo: look["accent-text"],
      colorSuccess: look.success,
      colorWarning: look.warning,
      colorError: look.danger,

      controlItemBgHover: look.hover,
      controlItemBgActive: look.selected,
      controlItemBgActiveHover: look.selected,

      borderRadius: 6 * (Number(look.round) || 0),
      fontFamily: look.font,
    },
    components: {
      Button: {
        // the fills of the looks can be gradients, `global.css` draws them
        defaultBg: look.elevated,
        defaultColor: look["button-text"],
        defaultHoverBg: look.elevated,
        defaultHoverColor: look["button-text-hover"],
        defaultHoverBorderColor: look.mark,
        primaryColor: look["on-accent"],
        dangerColor: look["on-danger"],
        // the title bar can have a pattern behind it
        colorBgContainerDisabled: look.elevated,
      },
      Checkbox: { colorWhite: look["on-accent"] },
      Select: { optionSelectedColor: look.text },
      Slider: {
        railBg: look.border,
        railHoverBg: look.border,
        trackBg: look.progress,
        trackHoverBg: look.progress,
        handleColor: look.mark,
        handleActiveColor: look.mark,
      },
      Switch: { colorTextQuaternary: look.sunken, colorTextTertiary: look.sunken },
      Tooltip: { colorBgSpotlight: look.elevated, colorTextLightSolid: look.text },
    },
  };
}
