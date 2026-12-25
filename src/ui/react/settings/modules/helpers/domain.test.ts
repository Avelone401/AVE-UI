import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import type { DiscordStatus, StartMenuItem } from "@seelen-ui/lib/types";
import { parse } from "yaml";

import {
  createProgram,
  describeDiscord,
  findInstalled,
  isAdded,
  KNOWN_PROGRAMS,
  nameOf,
  toApplicationId,
} from "./domain.ts";

function app(target: string | null, path = "C:\\Menu\\app.lnk"): StartMenuItem {
  return { path, umid: null, toast_activator: null, target, display_name: "App" };
}

const memReduct = KNOWN_PROGRAMS.find((program) => program.name === "Mem Reduct")!;

test("finds an installed program by its file, whatever its folder and its case", () => {
  const items = [app("C:\\Windows\\notepad.exe"), app("D:\\Tools\\MEMREDUCT.EXE")];
  assert.equal(findInstalled(memReduct, items), "D:\\Tools\\MEMREDUCT.EXE");
});

test("doesn't take a program with a similar name", () => {
  assert.equal(findInstalled(memReduct, [app("C:\\x\\memreduct.exe.bak"), app("C:\\memreduct.exe\\other.exe")]), null);
  assert.equal(findInstalled(memReduct, [app("C:\\x\\notmemreduct.exe")]), null);
});

test("doesn't take the uninstaller that is next to the program", () => {
  assert.equal(findInstalled(memReduct, [app("C:\\Program Files\\Mem Reduct\\uninstall.exe")]), null);
});

test("an item without target can be the program itself", () => {
  assert.equal(findInstalled(memReduct, [app(null, "D:\\Tools\\memreduct.exe")]), "D:\\Tools\\memreduct.exe");
  assert.equal(findInstalled(memReduct, [app(null)]), null);
});

test("the name of an added program comes from its file", () => {
  assert.equal(nameOf("C:\\Tools\\Disk Report.exe"), "Disk Report");
  assert.equal(nameOf("C:\\Menu\\My.App.lnk"), "My.App");
  assert.equal(nameOf("C:/Tools/tool"), "tool");
});

test("an added program starts as the user, without arguments", () => {
  const program = createProgram({ path: "C:\\Tools\\tool.exe" });
  assert.equal(program.name, "tool");
  assert.equal(program.args, "");
  assert.equal(program.elevated, false);
  assert.notEqual(program.id, createProgram({ path: "C:\\Tools\\tool.exe" }).id);
});

test("knows which actions are already on the menu", () => {
  const clean = createProgram({ name: "Clean", path: "C:\\X\\MemReduct.exe", args: "-clean" });
  assert.equal(isAdded([clean], "c:\\x\\memreduct.exe", "-clean"), true);
  assert.equal(isAdded([clean], "c:\\x\\memreduct.exe", "-clean:full"), false);
  assert.equal(isAdded([], "c:\\x\\memreduct.exe", "-clean"), false);
});

test("the known programs are complete", () => {
  for (const program of KNOWN_PROGRAMS) {
    assert.match(program.site, /^https:\/\//, program.name);
    assert.ok(program.files.every((file) => /^[^\\/]+\.exe$/i.test(file)), program.name);
    assert.ok(program.actions.length > 0, program.name);
    assert.equal(new Set(program.actions.map((action) => action.args)).size, program.actions.length, program.name);
  }
  assert.equal(new Set(KNOWN_PROGRAMS.map((program) => program.name)).size, KNOWN_PROGRAMS.length);
});

test("the id of the application is only its digits", () => {
  assert.equal(toApplicationId(" 1234 5678-9012345678\n"), "123456789012345678");
  assert.equal(toApplicationId("Application ID"), "");
});

test("explains each state of Discord", () => {
  const describe = (status: `${DiscordStatus}`, error: string | null = null) =>
    describeDiscord({ status: status as DiscordStatus, error });

  const states = [
    describe("NoApplication"),
    describe("NoApplication", "Invalid Client ID"),
    describe("NoPermission"),
    describe("NoPermission", "access_denied"),
    describe("AskingPermission"),
    describe("Closed"),
    describe("Connected"),
  ];

  const { helpers } = parse(readFileSync("src/ui/react/settings/i18n/translations/en.yml", "utf8"));
  for (const { text } of states) {
    const name = text.replace("helpers.discord.states.", "");
    assert.ok(helpers.discord?.states[name], text);
  }
  assert.equal(new Set(states.map((state) => state.text)).size, states.length);
  assert.equal(describe("NoPermission", "access_denied").reason, "access_denied");
});
