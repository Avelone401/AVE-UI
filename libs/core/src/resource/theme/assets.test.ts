import assert from "node:assert/strict";
import { test } from "node:test";
import type { AssetsTable } from "@seelen-ui/types";

import { assetsToCssVariables } from "./assets.ts";

const toUrl = (path: string): string => `http://asset.localhost/${encodeURIComponent(path)}`;

test("every asset becomes a css variable named after its file", () => {
  const assets = {
    "art.webp": String.raw`C:\AVE UI\static\themes\ave-teto\assets\art.webp`,
    "My photo_2.png": "https://example.com/photo.png",
  } as unknown as AssetsTable;

  assert.equal(
    assetsToCssVariables(assets, toUrl),
    [
      `--theme-asset--art-webp: url("http://asset.localhost/C%3A%5CAVE%20UI%5Cstatic%5Cthemes%5Cave-teto%5Cassets%5Cart.webp");`,
      `--theme-asset--Myphoto2-png: url("https://example.com/photo.png");`,
    ].join("\n"),
  );
});

test("a theme without assets adds nothing", () => {
  assert.equal(assetsToCssVariables(undefined, toUrl), "");
  assert.equal(assetsToCssVariables({} as AssetsTable, toUrl), "");
});

test("a location can't break out of the url", () => {
  const assets = { "a.png": `https://example.com/"); } body { color: red` } as unknown as AssetsTable;
  assert.equal(
    assetsToCssVariables(assets, toUrl),
    `--theme-asset--a-png: url("https://example.com/%22); } body { color: red");`,
  );
});
