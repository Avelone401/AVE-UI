import { getRootContainer } from "libs/ui/react/utils/index.ts";
import { mount } from "svelte";
import App from "./App.svelte";
import { SeelenCommand, Widget } from "@seelen-ui/lib";
import { onFilesDropped } from "libs/ui/svelte/utils/fileDrag.ts";
import { invoke } from "@tauri-apps/api/core";

import "./styles/variables.css";
import "@seelen-ui/lib/styles/reset.css";
import "./styles/global.css";

await Widget.getCurrent().init();

mount(App, {
  target: getRootContainer(),
});

onFilesDropped(async (paths) => {
  for (const path of paths) {
    await invoke(SeelenCommand.WegPinItem, { path });
  }
});
