import assert from "node:assert/strict";
import { test } from "node:test";

const FILES: Record<string, string> = {
  "./translations/en.yml": "title: Dock",
  "./translations/tr.yml": "title: Rıhtım",
  "./translations/de.yml": "title: Dock",
  "../menu/translations/de.yml": "close: Schließen",
  "../toolbar/translations/en.yml": "volume: Volume",
  "../toolbar/translations/tr.yml": "volume: Ses",
  "../late/translations/en.yml": "title: Late",
};
const page = { documentElement: { lang: "" } };

Object.assign(globalThis, {
  document: page,
  fetch: (file: string) => Promise.resolve(new Response(FILES[file] ?? "")),
});
const { addMessages, locale, t } = await import("./i18n.ts");

function translate(key: string): string {
  let text = "";
  t.subscribe((translate) => (text = translate(key)))();
  return text;
}

test("the page declares its language, the upper case of a letter depends on it", async () => {
  await locale.set("tr");
  assert.equal(page.documentElement.lang, "tr");
  assert.equal(translate("title"), "Rıhtım");
});

test("the texts of other widget can be used too, in every language", async () => {
  await addMessages("../toolbar/translations", "toolbar");
  assert.equal(translate("toolbar.volume"), "Ses");
  assert.equal(translate("title"), "Rıhtım");

  await locale.set("en");
  assert.equal(translate("toolbar.volume"), "Volume");
});

test("a text shown before its file arrives is updated, also in the first language", async () => {
  await locale.set("en");
  const seen: string[] = [];
  const unsubscribe = t.subscribe((translate) => seen.push(translate("late.title")));
  await addMessages("../late/translations", "late");
  unsubscribe();
  assert.equal(seen[0], "late.title");
  assert.equal(seen.at(-1), "Late");
});

test("a language that is still loading gets the added texts too", async () => {
  await Promise.all([locale.set("de"), addMessages("../menu/translations", "menu")]);
  assert.equal(translate("menu.close"), "Schließen");
});
