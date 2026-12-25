import assert from "node:assert/strict";
import { test } from "node:test";
import { hasPreview } from "./filePreviews.ts";

test("pictures, videos and documents with pages have a preview", () => {
  assert.ok(hasPreview("C:\\Users\\me\\Pictures\\cat.png"));
  assert.ok(hasPreview("C:\\Users\\me\\Pictures\\Camera Roll\\IMG_0001.JPG"));
  assert.ok(hasPreview("C:\\Users\\me\\Videos\\a.b.mp4"));
  assert.ok(hasPreview("C:/Users/me/Documents/invoice.pdf"));
});

test("the other files only have the icon of their type", () => {
  assert.ok(!hasPreview("C:\\Users\\me\\Music\\song.mp3"));
  assert.ok(!hasPreview("C:\\Users\\me\\Desktop\\Game.lnk"));
  assert.ok(!hasPreview("C:\\Users\\me\\my.png\\notes"));
  assert.ok(!hasPreview("C:\\Users\\me\\png"));
});
