import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import yaml from "js-yaml";

// The other languages are completed by a script, but Turkish is written by hand: when a text is
// added or changed in English this is what tells that the Turkish one is missing.

const PLACEHOLDER = /\{\{\s*\w+\s*\}\}|%\{\w+\}|<\/?\w+\s*\/?>/g;

function readYaml(file: string): unknown {
  return yaml.load(readFileSync(file, "utf8"));
}

function filesInside(dir: string): string[] {
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => path.join(entry.parentPath, entry.name));
}

/** `{ a: { b: "text" } }` => `{ "a.b": "text" }` */
function flatten(value: unknown, key = ""): Record<string, string> {
  if (typeof value !== "object" || value === null) {
    return { [key]: String(value ?? "") };
  }
  return Object.assign(
    {},
    ...Object.entries(value).map(([k, v]) => flatten(v, key ? `${key}.${k}` : k)),
  );
}

function placeholders(text: string): string[] {
  return [...new Set(text.match(PLACEHOLDER) ?? [])].sort();
}

function findProblems(name: string, en: unknown, tr: unknown): string[] {
  const english = flatten(en);
  const turkish = flatten(tr);
  const problems: string[] = [];

  for (const key of Object.keys(english)) {
    if (!turkish[key]?.trim()) {
      problems.push(`${name}: "${key}" is missing`);
    } else if (`${placeholders(turkish[key])}` !== `${placeholders(english[key]!)}`) {
      problems.push(`${name}: "${key}" has other placeholders`);
    }
  }
  for (const key of Object.keys(turkish)) {
    if (!(key in english)) problems.push(`${name}: "${key}" is not used anymore`);
  }
  return problems;
}

test("detects missing, unused and wrong texts", () => {
  assert.deepEqual(findProblems("x", { a: { b: "{{0}} items" } }, { a: { b: "{{0}} öğe" } }), []);
  assert.equal(findProblems("x", { a: "A", b: "B" }, { a: "A" }).length, 1);
  assert.equal(findProblems("x", { a: "A" }, { a: "A", b: "B" }).length, 1);
  assert.equal(findProblems("x", { a: "{{0}} items" }, { a: "öğe" }).length, 1);
});

test("the interface has all its texts in Turkish", () => {
  const files = [...filesInside("src/ui"), ...filesInside("src/background/i18n")]
    .filter((file) => path.basename(file) === "en.yml");
  assert.ok(files.length > 10);

  const problems = files.flatMap((file) =>
    findProblems(file, readYaml(file), readYaml(path.join(path.dirname(file), "tr.yml")))
  );
  assert.deepEqual(problems, []);
});

test("the bundled resources have their names and descriptions in Turkish", () => {
  const files = filesInside("src/static").filter((file) =>
    path.basename(path.dirname(file)) === "i18n" && file.endsWith(".yml")
  );
  assert.ok(files.length > 10);

  const problems = files.flatMap((file) => {
    const texts = readYaml(file) as Record<string, unknown>;
    return findProblems(file, texts.en, texts.tr);
  });
  assert.deepEqual(problems, []);
});
