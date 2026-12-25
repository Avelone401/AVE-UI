import { useDarkMode } from "libs/ui/react/utils/styling.ts";
import { ConfigProvider, type ConfigProviderProps } from "antd";
import trTR from "antd/es/locale/tr_TR";
import { useEffect } from "react";
import { Color, type SupportedLanguagesCode, Widget } from "@seelen-ui/lib";

import { Routing } from "./router.tsx";
import { ThumbnailGeneratorModal } from "./components/ThumbnailGeneratorModal/index.tsx";
import { WelcomeModal } from "./components/WelcomeModal/infra.tsx";
import { componentsTheme, look } from "./state/look.ts";
import { language } from "./state/mod.ts";
import { uiColors } from "./state/system.ts";

/** Texts that come with the components (empty tables, pickers, etc), in English by default. */
const COMPONENTS_LOCALES: Partial<Record<SupportedLanguagesCode, ConfigProviderProps["locale"]>> = {
  tr: trTR,
};

export function App() {
  const isDarkMode = useDarkMode();

  useEffect(() => {
    setTimeout(() => {
      let splashscreen = document.getElementById("splashscreen");
      splashscreen?.classList.add("vanish");
      setTimeout(() => splashscreen?.classList.add("hidden"), 300);
    }, 300);

    Widget.self.ready();
  }, []);

  const color = new Color(isDarkMode ? uiColors.value.accent_light : uiColors.value.accent_dark);

  return (
    <ConfigProvider
      componentSize="small"
      locale={COMPONENTS_LOCALES[language.value as SupportedLanguagesCode]}
      theme={componentsTheme(look.value, isDarkMode, color.toHexString())}
    >
      <Routing />
      <ThumbnailGeneratorModal />
      <WelcomeModal />
    </ConfigProvider>
  );
}
