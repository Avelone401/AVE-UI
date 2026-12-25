import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { contrast, lookAccent, parseColors, type Rgb } from "./look_accent.ts";

const STATIC = path.join(import.meta.dirname, "../../../../../src/static");
const TEXTS = ["surface", "elevated", "bar", "hover", "selected"];
const SIGNS = ["surface", "elevated", "bar"];

function readVariables(file: string): [string, string][] {
  const css = readFileSync(path.join(STATIC, file), "utf8");
  return [...css.matchAll(/^\s*--ave-([\w-]+):\s*([^;]+);/gm)].map(([, name, value]) => [name!, value!]);
}

/** Every AVE look, as the browser gives its variables: with the other ones already replaced. */
const looks = readdirSync(path.join(STATIC, "themes"))
  .filter((name) => name.startsWith("ave-"))
  .map((name) => {
    const variables = new Map([
      ...readVariables("theme-kit/_ave.scss"),
      ...readVariables(`themes/${name}/look.scss`),
    ]);
    const get = (variable: string): string =>
      (variables.get(variable) ?? "").replace(/var\(--ave-([\w-]+)\)/g, (_, other) => get(other));
    return { name, get };
  });

/** Grays, and light and dark tones of every hue, from dull to vivid. */
const accents: Rgb[] = [[0, 0, 0], [128, 128, 128], [255, 255, 255]];
for (let hue = 0; hue < 360; hue += 20) {
  for (const saturation of [0.3, 1]) {
    for (const lightness of [0.15, 0.5, 0.85]) {
      const chroma = saturation * Math.min(lightness, 1 - lightness);
      const channel = (n: number): number => {
        const k = (n + hue / 30) % 12;
        return Math.round(255 * (lightness - chroma * Math.max(-1, Math.min(k - 3, 9 - k, 1))));
      };
      accents.push([channel(0), channel(8), channel(4)]);
    }
  }
}

function lowestContrast(color: string, backgrounds: string[]): number {
  const [text] = parseColors(color);
  return Math.min(...backgrounds.flatMap(parseColors).map((background) => contrast(text!, background)));
}

test("reads the colors of a gradient", () => {
  assert.deepEqual(parseColors("linear-gradient(#ff0000 0 1px, #00ff80 2px)"), [[255, 0, 0], [0, 255, 128]]);
});

test("the colors are readable on every look, whatever the accent is", () => {
  assert.equal(looks.length, 42);
  const problems: string[] = [];
  for (const { name, get } of looks) {
    for (const accent of accents) {
      const colors = lookAccent(accent, get)!;
      const check = (what: string, value: number, min: number): void => {
        if (value < min) problems.push(`${name} with ${accent}: ${what} is ${value.toFixed(2)}:1`);
      };
      check("accent-text", lowestContrast(colors["accent-text"]!, TEXTS.map(get)), 4.5);
      if (get("button-text-hover") === get("accent-text")) {
        check("accent-text on a button", lowestContrast(colors["accent-text"]!, [get("button")]), 4.5);
      }
      check("accent", lowestContrast(colors.accent!, SIGNS.map(get)), 3);
      check("on-accent", lowestContrast(colors["on-accent"]!, [colors.accent!, colors["accent-hover"]!]), 4.5);
    }
  }
  assert.deepEqual(problems.slice(0, 10), [], `${problems.length} problems`);
});

test("a color that is already readable is used as it is", () => {
  const white = (): string => "#ffffff";
  assert.equal(lookAccent([10, 90, 200], white)!["accent-text"], "#0a5ac8");
  assert.equal(lookAccent([10, 90, 200], white)!.accent, "#0a5ac8");
});

test("the text on the accent is white if it only has to be a bit darker for it", () => {
  assert.equal(lookAccent([40, 120, 200], () => "#dbdbdb")!["on-accent"], "#ffffff");
  // it would disappear on a dark surface
  assert.equal(lookAccent([40, 120, 200], () => "#2f2f2f")!["on-accent"], "#000000");
  // it would be brown
  assert.equal(lookAccent([240, 210, 90], () => "#2f2f2f")!["on-accent"], "#000000");
});

test("only the lightness changes, a red accent never becomes another color", () => {
  const colors = lookAccent([219, 114, 125], () => "#dbdbdb")!;
  for (const name of ["accent", "accent-hover", "accent-text", "accent-soft", "accent-deep"]) {
    const [[r, g, b]] = parseColors(colors[name]!) as [Rgb];
    assert.ok(r > g + 20 && r > b + 20, `${name} is ${colors[name]}`);
  }
});

test("a gray accent stays gray", () => {
  const colors = lookAccent([128, 128, 128], () => "#2f2f2f")!;
  for (const [r, g, b] of Object.values(colors).flatMap(parseColors)) {
    assert.ok(Math.max(r, g, b) - Math.min(r, g, b) <= 2, `${r},${g},${b}`);
  }
});

test("a theme that isn't an AVE look keeps its colors", () => {
  assert.equal(lookAccent([219, 114, 125], () => ""), null);
});
