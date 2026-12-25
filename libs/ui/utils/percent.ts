/**
 * The place of the sign depends on the language: "50%" in English, "%50" in Turkish.
 *
 * @param value from 0 to 100
 */
export function formatPercent(value: number, locale: string): string {
  return new Intl.NumberFormat(locale, {
    style: "percent",
    maximumFractionDigits: 0,
    numberingSystem: "latn",
  }).format(value / 100);
}
