import assert from "node:assert/strict";
import { test } from "node:test";
import { Document } from "flexsearch";
import { foldText, matchesSearch } from "./search.ts";

test("finds a text no matter which kind of i is typed", () => {
  for (const search of ["ışık", "Işık", "IŞIK", "isik"]) {
    assert.ok(matchesSearch("Işık Ayarları", search), search);
  }
  for (const search of ["internet", "İnternet", "İNTERNET", "INTERNET"]) {
    assert.ok(matchesSearch("İnternet Gezgini", search), search);
  }
});

test("ignores the case and the accents", () => {
  assert.ok(matchesSearch("Görev Yöneticisi", "gorev"));
  assert.ok(matchesSearch("Düşük Poligon", "DÜŞÜK"));
  assert.ok(!matchesSearch("Düşük Poligon", "dither"));
});

test("an empty search matches everything", () => {
  assert.ok(matchesSearch("Dither", ""));
});

test("the index of the start menu finds the folded texts", () => {
  const index = new Document({
    document: { id: "id", index: ["name"] },
    tokenize: "forward",
  });
  index.add({ id: "light", name: foldText("Işık Ayarları") });
  for (const search of ["ışık", "IŞIK", "isik", "ayarları"]) {
    assert.deepEqual(index.search(foldText(search)).flatMap((r) => r.result), ["light"], search);
  }
});
