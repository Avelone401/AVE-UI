// Icon extraction step

import fs from "fs";
import path from "path";
// preact-render-to-string doesn't work here: react-icons emits real React elements
// ($$typeof: Symbol(react.element)), not Preact VNodes, so we need the real React SSR renderer.
import { renderToStaticMarkup } from "real-react-dom/server";
import { ICONS_DIR, ICONS_PACK, NODE_MODULES_DIR } from "../config.ts";
import { isPackOf, packIcons } from "./iconPack.ts";

const REACT_ICONS_DIR = path.join(NODE_MODULES_DIR, "react-icons");

/**
 * Extracts the SVG icons from the react-icons package and generates their TypeScript types:
 * - a single file with all of them, that is embedded in the app
 * - one file for each icon, only on development builds as the dev server serves them
 *
 * Nothing is done if they were already extracted.
 */
export async function extractIcons(isProd: boolean): Promise<void> {
  const { version } = JSON.parse(fs.readFileSync(path.join(REACT_ICONS_DIR, "package.json"), "utf8"));
  const source = `react-icons@${version}`;

  const shouldPack = !fs.existsSync(ICONS_PACK) || !isPackOf(source, fs.readFileSync(ICONS_PACK));
  const shouldExtract = !isProd && !fs.existsSync(ICONS_DIR);
  if (!shouldPack && !shouldExtract) {
    console.info("Icons already extracted, skipping...");
    return;
  }

  console.info("Extracting SVG Lazy Icons");
  console.time("Lazy Icons");
  const icons = await renderIcons();

  if (shouldPack) {
    fs.mkdirSync(path.dirname(ICONS_PACK), { recursive: true });
    fs.writeFileSync(ICONS_PACK, await packIcons(source, icons));
  }

  if (shouldExtract) {
    fs.mkdirSync(ICONS_DIR, { recursive: true });
    for (const [name, svg] of icons) {
      fs.writeFileSync(path.join(ICONS_DIR, `${name}.svg`), svg);
    }
  }

  console.timeEnd("Lazy Icons");
}

async function renderIcons(): Promise<Map<string, string>> {
  const icons = new Map<string, string>();
  let tsFile = "// This file is generated on build, do not edit.\nexport type IconName =";

  for (const entry of fs.readdirSync(REACT_ICONS_DIR)) {
    const isDir = fs.statSync(path.join(REACT_ICONS_DIR, entry)).isDirectory();
    if (!isDir || entry === "lib") {
      continue;
    }

    console.info(`Extracting icon family: ${entry}`);

    const family = await import(`react-icons/${entry}`);
    for (const [name, ElementConstructor] of Object.entries(family)) {
      if (typeof ElementConstructor !== "function") {
        continue;
      }
      const element = ElementConstructor({ size: "1em" });
      const svg = renderToStaticMarkup(element);
      if (!svg.startsWith("<svg")) {
        throw new Error(`Invalid SVG: ${svg}`);
      }
      icons.set(name, svg);
    }

    tsFile += `\n  | keyof typeof import("react-icons/${entry}")`;
  }

  tsFile += ";\n";
  fs.writeFileSync("./libs/ui/icons.ts", tsFile);
  return icons;
}
