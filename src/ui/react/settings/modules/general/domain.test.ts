import assert from "node:assert/strict";
import { test } from "node:test";
import type { Settings } from "@seelen-ui/lib/types";

import { ACCENT_SOURCES, accentSourceOf, withAccentSource } from "./domain.ts";

function settings(themesFollowAccent: boolean, useAccentColor: boolean): Settings {
  return {
    themesFollowAccent,
    language: "tr",
    byWidget: { "@seelen/wallpaper-manager": { useAccentColor, interval: 60 }, "@seelen/weg": { size: 30 } },
  } as unknown as Settings;
}

test("a new user has the color of the theme", () => {
  assert.equal(accentSourceOf(settings(false, false)), "theme");
});

test("the color of the wallpaper was already chosen on the page of the wallpapers", () => {
  assert.equal(accentSourceOf(settings(false, true)), "wallpaper");
});

test("what is chosen is what is shown, whatever was there before", () => {
  for (const before of [settings(false, false), settings(true, false), settings(false, true), settings(true, true)]) {
    for (const source of ACCENT_SOURCES) {
      assert.equal(accentSourceOf(withAccentSource(before, source)), source);
    }
  }
});

test("the wallpaper stops changing the color once another one is chosen", () => {
  for (const source of ["theme", "custom"] as const) {
    const { byWidget } = withAccentSource(settings(false, true), source);
    assert.equal(byWidget["@seelen/wallpaper-manager"].useAccentColor, false);
  }
});

test("the other settings stay as they were", () => {
  const before = settings(false, false);
  const after = withAccentSource(before, "wallpaper");
  assert.equal(after.language, "tr");
  assert.equal(after.byWidget["@seelen/wallpaper-manager"].interval, 60);
  assert.equal(after.byWidget["@seelen/weg"], before.byWidget["@seelen/weg"]);
  assert.equal(before.byWidget["@seelen/wallpaper-manager"].useAccentColor, false);
});
