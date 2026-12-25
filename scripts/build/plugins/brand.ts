// Name shown to the user.
//
// AVE UI is based on Seelen UI and its translations keep the original name, so they can still be
// updated from that project. The name is replaced while building.
//
// `libs/utils/src/brand.rs` does the same for the texts of the app: both have to give the same
// result for `libs/utils/src/brand.examples.json`.

const APP_NAME = "AVE UI";

// Code names like `SeelenCommand` are left alone. The long texts are split into lines, so there can
// be a line break between both words of the name.
const ORIGINAL_NAME = /Seelen(?![A-Z][a-z])(?:[^\S\n]*-?(?:UI|[Uu]i(?!\p{Ll}))|\s+-?UI(?!:))?(?=(\p{Ll})?)/gu;

export function applyBrand(text: string): string {
  return text
    .replaceAll("slu-service", "ave-ui-service")
    // a suffix written together with the name is split with a hyphen
    .replace(ORIGINAL_NAME, (_match, suffix?: string) => (suffix ? `${APP_NAME}-` : APP_NAME));
}
