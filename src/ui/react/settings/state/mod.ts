import { invoke, SeelenCommand, SeelenEvent, subscribe } from "@seelen-ui/lib";
import { batch, computed, effect, signal } from "@preact/signals";
import { Modal } from "antd";
import { monitors } from "./system";
import { cloneDeep } from "lodash";
import i18n from "../i18n";
import { hasPermissionsChanges, restorePermissionsToLastSaved, savePermissions } from "./permissions";
import type { Settings } from "@seelen-ui/lib/types";

export const DEFAULT_SETTINGS = await invoke(SeelenCommand.StateGetDefaultSettings);

export const settings = signal(await invoke(SeelenCommand.StateGetSettings, { path: null }));
const initialSettings = signal(JSON.stringify(settings.value));
subscribe(SeelenEvent.StateSettingsChanged, ({ payload }) => {
  settings.value = payload;
  initialSettings.value = JSON.stringify(payload);
});

export const language = computed(() => settings.value.language);

const hasSettingsChanges = computed(() => initialSettings.value !== JSON.stringify(settings.value));
export const hasChanges = computed(() => hasSettingsChanges.value || hasPermissionsChanges.value);
export const needRestart = signal(false);

const bundledAppConfigs = await invoke(SeelenCommand.StateGetSettingsByApp);
export const appsConfig = computed(() => [...bundledAppConfigs, ...settings.value.byApp]);

export async function saveSettings() {
  try {
    if (hasPermissionsChanges.value) {
      await savePermissions();
    }
  } catch (error) {
    Modal.error({
      title: i18n.t("save_error"),
      content: String(error),
      centered: true,
    });
  }

  if (!hasSettingsChanges.value) {
    return;
  }

  const s = settings.value;

  const referenced = new Set<string>();
  const wallConfig = s.byWidget["@seelen/wallpaper-manager"];
  if (wallConfig?.defaultCollection) referenced.add(wallConfig.defaultCollection);
  Object.values(s.monitorsV3).forEach((m) => {
    if (m.wallpaperCollection) referenced.add(m.wallpaperCollection);
    Object.values(m.byWorkspace ?? {}).forEach((ws) => {
      if (ws.wallpaperCollection) referenced.add(ws.wallpaperCollection);
    });
  });

  const cleaned = {
    ...s,
    wallpaperCollections: s.wallpaperCollections.filter((c) => !c.hidden || referenced.has(c.id)),
  };

  try {
    initialSettings.value = JSON.stringify(cleaned);
    settings.value = cleaned;
    await invoke(SeelenCommand.StateWriteSettings, {
      settings: cleaned,
    });
  } catch (error) {
    Modal.error({
      title: i18n.t("save_error"),
      content: String(error),
      centered: true,
    });
  }
}

const defaultMonitorConfig = await invoke(SeelenCommand.StateGetDefaultMonitorSettings);
effect(() => {
  const missing = monitors.value.filter(({ id }) => !settings.peek().monitorsV3[id]);
  if (missing.length === 0) {
    return;
  }
  const withMissing = (state: Settings): Settings => ({
    ...state,
    monitorsV3: {
      ...state.monitorsV3,
      ...Object.fromEntries(missing.map(({ id }) => [id, cloneDeep(defaultMonitorConfig)])),
    },
  });
  // on both, otherwise what the user hasn't saved yet would look like saved
  batch(() => {
    initialSettings.value = JSON.stringify(withMissing(JSON.parse(initialSettings.peek())));
    settings.value = withMissing(settings.peek());
  });
});

effect(() => {
  i18n.changeLanguage(language.value);
});

export function restoreToLastSaved() {
  settings.value = JSON.parse(initialSettings.value);
  restorePermissionsToLastSaved();
}
