import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";

/** Source files of the interface, the tests are left out. */
const sources = ["src/ui", "libs/ui", "libs/core/src"]
  .flatMap((dir) =>
    readdirSync(dir, { recursive: true, withFileTypes: true })
      .filter((entry) => entry.isFile() && /(?<!\.test)\.(ts|tsx|svelte|html)$/.test(entry.name))
      .map((entry) => path.join(entry.parentPath, entry.name))
  )
  .map((file) => ({
    file: file.replaceAll("\\", "/"),
    code: readFileSync(file, "utf8"),
  }));

function filesWith(pattern: RegExp): string[] {
  return sources.filter(({ code }) => pattern.test(code)).map(({ file }) => file);
}

test("the servers of Seelen UI are only used to look for updates of its resources", () => {
  assert.ok(sources.length > 200);
  assert.deepEqual(filesWith(/\/\/(?!discord\.)[\w-]+\.seelen\.(io|dev)/), [
    "src/ui/react/settings/state/resources.ts",
  ]);
});

test("the updates are only looked for when the user presses the button", () => {
  assert.deepEqual(filesWith(/checkResourcesUpdates\(/).toSorted(), [
    "src/ui/react/settings/modules/resources/ResourceCard.tsx",
    "src/ui/react/settings/state/resources.ts",
  ]);

  const card = sources.find(({ file }) => file.endsWith("/ResourceCard.tsx"))!.code;
  const caller = /async function (\w+)\([^)]*\)[^{]*\{[^}]*checkResourcesUpdates\(/.exec(card)?.[1];
  assert.ok(caller, "checkResourcesUpdates is called outside of a function");
  // the declaration is the only place with parentheses, the button gets the function itself
  assert.equal(card.match(new RegExp(`\\b${caller}\\(`, "g"))!.length, 1);
  assert.equal(card.match(new RegExp(`onClick=\\{${caller}\\}`, "g"))?.length, 1);
});
