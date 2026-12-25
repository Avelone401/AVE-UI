import assert from "node:assert/strict";
import { test } from "node:test";
import type { UserAppWindow } from "@seelen-ui/lib/types";
import type { AppOrFileWegItem } from "../types.ts";
import { getRedundantItems, getWindowsForItem } from "./itemWindows.ts";

const LOCAL = "C:\\Users\\me\\AppData\\Local";

function item(path: string, extra: Partial<AppOrFileWegItem> = {}): AppOrFileWegItem {
  return {
    id: path,
    type: "AppOrFile",
    displayName: "",
    umid: null,
    path,
    pinned: true,
    preventPinning: false,
    relaunch: null,
    ...extra,
  };
}

function launching(command: string, args: string | string[] | null = null): Partial<AppOrFileWegItem> {
  return { relaunch: { command, args, workingDir: null, icon: null } };
}

function appWindow(id: string, path: string | null, umid: string | null = null): UserAppWindow {
  return { id, umid, process: { id: 1, path } } as unknown as UserAppWindow;
}

const ids = (windows: UserAppWindow[]) => windows.map((w) => w.id);

const discordPin = item("C:\\Pinned\\Discord.lnk", {
  umid: "com.squirrel.Discord.Discord",
  ...launching(`${LOCAL}\\Discord\\Discord.exe`, "--processStart Discord.exe"),
});
const discordWindow = appWindow("1", `${LOCAL}\\Discord\\phoenix-2.0.102170\\Discord.exe`);

test("a window with an app id only belongs to the item with that id", () => {
  const windows = [
    appWindow("1", "C:\\Brave\\brave.exe", "Brave"),
    appWindow("2", "C:\\Brave\\brave.exe", "Brave.App"),
  ];
  assert.deepEqual(ids(getWindowsForItem(item("C:\\Brave\\brave.exe", { umid: "Brave" }), windows)), ["1"]);
  assert.deepEqual(ids(getWindowsForItem(item("C:\\Brave\\brave.exe"), windows)), []);
});

test("a window without app id belongs to the item of its program", () => {
  const windows = [appWindow("1", "c:\\spotify\\SPOTIFY.exe"), appWindow("2", null)];
  assert.deepEqual(ids(getWindowsForItem(item("C:\\Spotify\\Spotify.exe"), windows)), ["1"]);
  assert.deepEqual(ids(getWindowsForItem(item("C:\\Spotify.lnk", launching("C:\\Spotify\\Spotify.exe")), windows)), [
    "1",
  ]);
  assert.deepEqual(ids(getWindowsForItem(item(""), windows)), []);
});

test("an app that updates itself into another folder still belongs to its pinned icon", () => {
  assert.deepEqual(ids(getWindowsForItem(discordPin, [discordWindow])), ["1"]);

  const oldVersion = item(`${LOCAL}\\Discord\\app-1.0.9275\\Discord.exe`);
  assert.deepEqual(ids(getWindowsForItem(oldVersion, [discordWindow])), ["1"]);

  const teams = appWindow("2", `${LOCAL}\\Teams\\current\\Teams.exe`);
  assert.deepEqual(ids(getWindowsForItem(item(`${LOCAL}\\Teams\\Teams.exe`), [teams])), ["2"]);
});

test("the updater of an app stands for the program that it starts", () => {
  const slack = appWindow("1", `${LOCAL}\\slack\\app-4.41.98\\slack.exe`);
  const updater = `${LOCAL}\\slack\\Update.exe`;
  for (const args of ["--processStart slack.exe", '--processStart "slack.exe" --x', ["--processStart", "slack.exe"]]) {
    assert.deepEqual(ids(getWindowsForItem(item("C:\\Slack.lnk", launching(updater, args)), [slack])), ["1"]);
  }
  assert.deepEqual(ids(getWindowsForItem(item("C:\\Slack.lnk", launching(updater)), [slack])), []);
});

test("products installed side by side keep their own icon", () => {
  const cad = "C:\\Program Files\\Autodesk";
  assert.deepEqual(
    ids(getWindowsForItem(item(`${cad}\\AutoCAD 2025\\acad.exe`), [appWindow("1", `${cad}\\AutoCAD 2026\\acad.exe`)])),
    [],
  );
  assert.deepEqual(
    ids(getWindowsForItem(item("C:\\Python311\\pythonw.exe"), [appWindow("1", "C:\\Python312\\pythonw.exe")])),
    [],
  );
  // another program of the same folder
  assert.deepEqual(
    ids(getWindowsForItem(discordPin, [appWindow("1", `${LOCAL}\\Discord\\app-1.0.9275\\Update.exe`)])),
    [],
  );
});

test("different programs with the same launcher keep their own icon", () => {
  const first = item("C:\\Tools\\alpha-1.0\\launcher.exe");
  const windows = [
    appWindow("1", "C:\\Tools\\alpha-1.2\\launcher.exe"),
    appWindow("2", "C:\\Tools\\beta-2.0\\launcher.exe"),
  ];
  assert.deepEqual(ids(getWindowsForItem(first, windows)), ["1"]);
});

test("a second icon is dropped once a pinned one has its windows", () => {
  const second = item(`${LOCAL}\\Discord\\phoenix-2.0.102170\\Discord.exe`, { pinned: false });
  assert.deepEqual([...getRedundantItems([second, discordPin], [discordWindow])], [second.id]);
  assert.deepEqual([...getRedundantItems([second], [discordWindow])], []);
});

test("an icon that is only open is dropped with its last window, a pinned one stays", () => {
  const open = item("C:\\Notes\\notes.exe", { pinned: false });
  assert.deepEqual([...getRedundantItems([open, discordPin], [])], [open.id]);
  assert.deepEqual([...getRedundantItems([open, discordPin], [appWindow("1", "C:\\Notes\\notes.exe")])], []);
});
