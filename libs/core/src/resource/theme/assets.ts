import type { AssetsTable } from "@seelen-ui/types";

/**
 * Lets the styles of a theme use its own files: `assets/art.webp` becomes the variable
 * `--theme-asset--art-webp: url("…")`. Only letters, numbers and dashes are kept in the name, same
 * as in the `--wallpaper-asset--*` variables of the wallpapers.
 *
 * @param toUrl converts the path of a local file into something the webview can load
 */
export function assetsToCssVariables(
  assets: AssetsTable | undefined,
  toUrl: (path: string) => string,
): string {
  return Object.entries(assets ?? {})
    .map(([file, location]) => {
      const name = file.replaceAll(".", "-").replace(/[^a-zA-Z0-9-]/g, "");
      const url = location.includes("://") ? location : toUrl(location);
      return `--theme-asset--${name}: url("${escapeUrl(url)}");`;
    })
    .join("\n");
}

function escapeUrl(url: string): string {
  return url.replace(/["\\\n\r]/g, encodeURIComponent);
}
