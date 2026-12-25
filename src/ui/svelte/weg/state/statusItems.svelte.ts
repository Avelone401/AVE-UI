import { invoke, PluginList, SeelenCommand } from "@seelen-ui/lib";
import type { Plugin, PluginId, ToolbarState, WidgetId } from "@seelen-ui/lib/types";
import { listen } from "@tauri-apps/api/event";
import { debounce } from "lodash";
import {
  addPluginToToolbar,
  defaultToolbarState,
  removeItemFromToolbar,
  replaceVariantInToolbar,
} from "libs/ui/toolbarVariants.ts";
import { addMessages } from "libs/ui/svelte/utils/i18n.ts";
import { reorderStatusItems } from "./statusItems.ts";

const TOOLBAR_WIDGET_ID = "@seelen/fancy-toolbar" as WidgetId;
const TOOLBAR_MESSAGES = "toolbar";

let toolbar = $state.raw<ToolbarState | null>(null);
let toolbarPlugins = $state.raw<Plugin[]>([]);
let initialized = false;
let initPromise: Promise<void> | null = null;

async function writeToolbar(state: ToolbarState) {
  await invoke(SeelenCommand.StateWriteToolbarItems, { items: state });
}

const saveToolbarDebounced = debounce((state: ToolbarState) => {
  writeToolbar(state);
}, 300);

function ensureListeners() {
  if (initialized) return;
  initialized = true;

  PluginList.onChange((list) => {
    toolbarPlugins = list.asArray().filter((plugin) => plugin.target === TOOLBAR_WIDGET_ID);
  });

  listen<ToolbarState>("toolbar::items-changed", ({ payload }) => {
    if (JSON.stringify(payload) !== JSON.stringify(toolbar)) {
      toolbar = payload;
    }
  });
}

export function ensureStatusToolbarLoaded(): Promise<void> {
  ensureListeners();
  if (!initPromise) {
    initPromise = (async () => {
      const [items, list] = await Promise.all([
        invoke(SeelenCommand.StateGetToolbarItems),
        PluginList.getAsync(),
        addMessages("../fancy-toolbar/translations", TOOLBAR_MESSAGES),
      ]);
      toolbarPlugins = list.asArray().filter((plugin) => plugin.target === TOOLBAR_WIDGET_ID);
      toolbar = items;
    })();
  }
  return initPromise;
}

export const statusToolbarState = {
  get toolbar() {
    return toolbar;
  },
  get plugins() {
    return toolbarPlugins;
  },
};

export const statusToolbarActions = {
  reorder(orderedVisibleIds: string[]) {
    if (!toolbar) return;
    const next = reorderStatusItems(toolbar, orderedVisibleIds);
    toolbar = next;
    saveToolbarDebounced(next);
  },
  flushSave() {
    saveToolbarDebounced.flush();
  },
  togglePlugin(id: PluginId, checked: boolean): boolean {
    if (!toolbar) return false;
    saveToolbarDebounced.cancel();
    if (checked) {
      const { state, replaced } = addPluginToToolbar(toolbar, id, "right");
      toolbar = state;
      writeToolbar(state);
      return replaced;
    }
    const next = removeItemFromToolbar(toolbar, id);
    toolbar = next;
    writeToolbar(next);
    return false;
  },
  switchVariant(fromId: string, toId: PluginId) {
    if (!toolbar) return;
    saveToolbarDebounced.cancel();
    const next = replaceVariantInToolbar(toolbar, fromId, toId);
    toolbar = next;
    writeToolbar(next);
  },
  removeItem(id: string) {
    if (!toolbar) return;
    saveToolbarDebounced.cancel();
    const next = removeItemFromToolbar(toolbar, id);
    toolbar = next;
    writeToolbar(next);
  },
  restoreDefault() {
    saveToolbarDebounced.cancel();
    const next = defaultToolbarState();
    toolbar = next;
    writeToolbar(next);
  },
};
