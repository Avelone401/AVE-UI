import assert from "node:assert/strict";
import { test } from "node:test";
import type { ContextMenuItem, HelperProgram } from "@seelen-ui/lib/types";

import { getHelpersMenu, getHelpersMenuAction, getLaunch } from "./helperPrograms.ts";

const labels = { title: "Tools", freeMemory: "Free memory", manage: "Edit" };

const wizTree: HelperProgram = {
  id: "11111111-1111-4111-8111-111111111111",
  name: "WizTree",
  path: "C:\\Program Files\\WizTree\\WizTree64.exe",
  args: "",
  elevated: false,
};
const cleaner: HelperProgram = {
  id: "22222222-2222-4222-8222-222222222222",
  name: "Clean",
  path: "C:\\Tools\\cleaner.exe",
  args: "-clean:full",
  elevated: true,
};

function itemsOf(programs: HelperProgram[]): Extract<ContextMenuItem, { type: "Item" }>[] {
  const menu = getHelpersMenu(programs, labels, "menu-id", "clicked");
  assert.equal(menu.type, "Submenu");
  return (menu as Extract<ContextMenuItem, { type: "Submenu" }>).items.filter((item) => item.type === "Item");
}

test("without programs there are only the tools of AVE UI", () => {
  assert.deepEqual(itemsOf([]).map((item) => item.label), ["Free memory", "Edit"]);
});

test("the programs keep the order of the user", () => {
  const items = itemsOf([wizTree, cleaner]);
  assert.deepEqual(items.map((item) => item.label), ["Free memory", "WizTree", "Clean", "Edit"]);
  assert.ok(items.every((item) => item.callbackEvent === "clicked"));
});

test("each item does its own thing", () => {
  const programs = [wizTree, cleaner];
  const actions = itemsOf(programs).map((item) => getHelpersMenuAction(item.key, programs));
  assert.deepEqual(actions, [
    { type: "FreeMemory" },
    { type: "Launch", program: wizTree },
    { type: "Launch", program: cleaner },
    { type: "Manage" },
  ]);
});

test("a program removed while the menu was open does nothing", () => {
  const [, item] = itemsOf([wizTree]);
  assert.equal(getHelpersMenuAction(item!.key, []), null);
});

test("a program starts on its own folder, like from its shortcut", () => {
  assert.deepEqual(getLaunch(wizTree), {
    program: wizTree.path,
    args: null,
    workingDir: "C:\\Program Files\\WizTree",
    elevated: false,
  });
  assert.deepEqual(getLaunch(cleaner), {
    program: cleaner.path,
    args: "-clean:full",
    workingDir: "C:\\Tools",
    elevated: true,
  });
});

test("a shortcut keeps its own folder", () => {
  assert.equal(getLaunch({ ...wizTree, path: "C:\\Menu\\WizTree.LNK" }).workingDir, null);
});

test("the folder of a program on the root of a disk keeps its slash", () => {
  assert.equal(getLaunch({ ...wizTree, path: "D:\\tool.exe" }).workingDir, "D:\\");
});
