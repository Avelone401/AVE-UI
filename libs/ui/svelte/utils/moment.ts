import moment from "moment";
import "moment/min/locales";

const MOMENT_LOCALES: Record<string, string> = { no: "nb" };

// The clocks of the Turkish computers and phones are read as AM and PM, moment writes "ÖÖ" and "ÖS".
const selected = moment.locale();
moment.updateLocale("tr", {
  meridiem(hours, _minutes, isLower) {
    const text = hours < 12 ? "AM" : "PM";
    return isLower ? text.toLowerCase() : text;
  },
});
moment.locale(selected); // the update also selects the language

/** Name that moment gives to a language of the app, the texts of all of them are loaded with this file. */
export function toMomentLocale(lang: string): string {
  return MOMENT_LOCALES[lang] ?? lang.toLowerCase();
}
