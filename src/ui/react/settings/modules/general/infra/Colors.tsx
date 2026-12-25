import { Color, invoke, SeelenCommand } from "@seelen-ui/lib";
import { ColorPicker, type ColorPickerProps, Select } from "antd";
import { useTranslation } from "react-i18next";

import { settings } from "../../../state/mod.ts";
import { uiColors } from "../../../state/system.ts";
import { ACCENT_SOURCES, type AccentSource, accentSourceOf, withAccentSource } from "../domain.ts";

import { SettingsGroup, SettingsOption } from "../../../components/SettingsBox/index.tsx";
import cs from "./index.module.css";
import { useComputed } from "@preact/signals";

function setAccentSource(source: AccentSource) {
  settings.value = withAccentSource(settings.value, source);
}

/** The color is of the whole system, the look of Windows changes with it. */
const setAccentColor: ColorPickerProps["onChangeComplete"] = (picked) => {
  const { r, g, b } = picked.toRgb();
  invoke(SeelenCommand.SystemSetAccentColor, { color: { r, g, b, a: 255 } }).catch(console.error);
  setAccentSource("custom");
};

export function Colors() {
  const colors = useComputed(() => ({
    accent_light: new Color(uiColors.value.accent_light),
    accent_lighter: new Color(uiColors.value.accent_lighter),
    accent_lightest: new Color(uiColors.value.accent_lightest),
    accent: new Color(uiColors.value.accent),
    accent_dark: new Color(uiColors.value.accent_dark),
    accent_darker: new Color(uiColors.value.accent_darker),
    accent_darkest: new Color(uiColors.value.accent_darkest),
  })).value;

  const { t } = useTranslation();

  return (
    <SettingsGroup>
      <SettingsOption
        label={<b>{t("general.theme_color")}</b>}
        description={t("general.theme_color_description")}
        action={
          <Select
            style={{ width: 200 }}
            value={accentSourceOf(settings.value)}
            onChange={setAccentSource}
            options={ACCENT_SOURCES.map((source) => ({ value: source, label: t(`general.theme_color_${source}`) }))}
          />
        }
      />

      <SettingsOption
        label={t("general.accent_color")}
        action={
          <ColorPicker
            value={colors.accent.toHexString()}
            onChangeComplete={setAccentColor}
            disabledAlpha
            disabledFormat
            showText
          />
        }
      />

      <div className={cs.palette}>
        <div style={{ backgroundColor: colors.accent_darkest.toHexString() }} />
        <div style={{ backgroundColor: colors.accent_darker.toHexString() }} />
        <div style={{ backgroundColor: colors.accent_dark.toHexString() }} />
        <div style={{ backgroundColor: colors.accent.toHexString() }} />
        <div style={{ backgroundColor: colors.accent_light.toHexString() }} />
        <div style={{ backgroundColor: colors.accent_lighter.toHexString() }} />
        <div style={{ backgroundColor: colors.accent_lightest.toHexString() }} />
      </div>
    </SettingsGroup>
  );
}
