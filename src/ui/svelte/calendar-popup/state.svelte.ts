import { Settings } from "@seelen-ui/lib";
import type { Settings as SettingsType, StartOfWeek } from "@seelen-ui/lib/types";
import { locale } from "./i18n/index.ts";
import moment from "moment";
import { toMomentLocale } from "libs/ui/svelte/utils/moment.ts";

let settings = $state<SettingsType>(await Settings.getAsync());
Settings.onChange((s) => (settings = s));

// Local reactive state
let viewMode = $state<"month" | "year">("month");

const startDayMap: Record<StartOfWeek, number> = {
  Sunday: 0,
  Monday: 1,
  Saturday: 6,
};

$effect.root(() => {
  $effect(() => {
    const lang = settings.language;
    locale.set(lang);

    const momentLang = toMomentLocale(lang);
    const startDay = startDayMap[settings.startOfWeek] ?? 0;

    moment.updateLocale(momentLang, {
      week: { dow: startDay },
      postformat: (str: string) => str,
    });
  });
});

class State {
  get viewMode() {
    return viewMode;
  }
  set viewMode(value: "month" | "year") {
    viewMode = value;
  }
  get settings() {
    return settings;
  }
  get momentLang() {
    return toMomentLocale(settings.language);
  }
}

export const globalState = new State();
