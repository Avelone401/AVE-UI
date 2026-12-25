import assert from "node:assert/strict";
import { test } from "node:test";
import type { Theme, ThemeId } from "@seelen-ui/lib/types";

import { DEFAULT_THEME, toggleTheme } from "./domain.ts";

const ids = (...names: string[]) => names as ThemeId[];

const themes = [
  { id: DEFAULT_THEME, sharedStyles: "full look" },
  { id: "@ave/teto", sharedStyles: "full look" },
  { id: "@ave/krom", sharedStyles: "full look" },
  { id: "@eythaann/bubbles", sharedStyles: null },
  { id: "@someone/dock", sharedStyles: "" },
] as Theme[];

test("a full look replaces the other one and leaves the small themes alone", () => {
  const active = ids(DEFAULT_THEME, "@eythaann/bubbles", "@ave/teto", "@someone/dock");
  assert.deepEqual(
    toggleTheme(active, ids("@ave/krom")[0]!, themes),
    ids(DEFAULT_THEME, "@eythaann/bubbles", "@someone/dock", "@ave/krom"),
  );
});

test("a small theme is added on top of the active ones", () => {
  assert.deepEqual(
    toggleTheme(ids(DEFAULT_THEME, "@ave/teto"), ids("@eythaann/bubbles")[0]!, themes),
    ids(DEFAULT_THEME, "@ave/teto", "@eythaann/bubbles"),
  );
});

test("an active theme is turned off and the default one always stays", () => {
  assert.deepEqual(
    toggleTheme(ids(DEFAULT_THEME, "@ave/teto"), ids("@ave/teto")[0]!, themes),
    ids(DEFAULT_THEME),
  );
  assert.deepEqual(
    toggleTheme(ids(DEFAULT_THEME, "@ave/teto"), DEFAULT_THEME, themes),
    ids(DEFAULT_THEME, "@ave/teto"),
  );
});

test("the themes that are no longer installed are dropped", () => {
  assert.deepEqual(
    toggleTheme(ids(DEFAULT_THEME, "@gone/theme"), ids("@ave/teto")[0]!, themes),
    ids(DEFAULT_THEME, "@ave/teto"),
  );
});
