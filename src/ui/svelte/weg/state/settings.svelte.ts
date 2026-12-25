import { invoke, RuntimeStyleSheet, SeelenCommand, Widget } from "@seelen-ui/lib";
import { Alignment, FancyToolbarSide, HideMode, SeelenWegSide, type WidgetId } from "@seelen-ui/lib/types";
import { getDockLayout, isSingleBar, isToolbarOnMonitor } from "libs/ui/dockLayout.ts";
import { isTouchPrimary } from "libs/ui/svelte/utils";
import { locale } from "../i18n/index.ts";
import { declareDocumentAsLayeredHitbox } from "libs/ui/react/utils/layered.ts";
import { systemState } from "./system.svelte.ts";
import { settings as _settings } from "./getters.svelte.ts";
import { dateState } from "libs/ui/svelte/runes/date.svelte.ts";
import { rootEffectAsync } from "libs/ui/svelte/utils/RootEffect.svelte.ts";

export const PREVIEW_WIDGET_ID = "@seelen/weg-preview" as WidgetId;

let isWidgetReady = $state(false);
const userSettings = $derived(_settings.value.byWidget["@seelen/weg"]);
const settings = $derived({ ...userSettings, ...getDockLayout(userSettings) });
const _isPreviewWidgetEnabled = $derived.by(() => {
  const globalEnabled = _settings.value.byWidget[PREVIEW_WIDGET_ID]?.enabled !== false;
  const monitorEnabled = _settings.value.monitorsV3[systemState.currentMonitor.id]
    ?.byWidget[PREVIEW_WIDGET_ID]?.enabled !== false;
  return globalEnabled && monitorEnabled;
});

/** side of the screen where the toolbar is, `null` without a toolbar on this monitor */
const toolbarSide = $derived(
  isToolbarOnMonitor(_settings.value, systemState.currentMonitor.id)
    ? _settings.value.byWidget["@seelen/fancy-toolbar"].position
    : null,
);

const workArea = $derived.by(() => {
  const workArea = systemState.currentMonitor.rect;
  const tbConfig = _settings.value.byWidget["@seelen/fancy-toolbar"];

  const tbSize = Math.round(
    (tbConfig.itemSize + tbConfig.padding * 2 + tbConfig.margin * 2) *
      systemState.currentMonitor.scaleFactor,
  );

  switch (toolbarSide) {
    case FancyToolbarSide.Top:
      return { ...workArea, top: workArea.top + tbSize };
    case FancyToolbarSide.Bottom:
      return { ...workArea, bottom: workArea.bottom - tbSize };
  }

  return workArea;
});

const widgetRect = $derived.by(() => {
  const wa = workArea;
  const hitboxRect = { ...workArea };
  const webviewRect = { ...workArea };

  const size = Math.round(
    (settings.size + settings.padding * 2 + settings.margin * 2) *
      systemState.currentMonitor.scaleFactor,
  );

  const buffer = isTouchPrimary.value ? 0 : Math.round(24 * systemState.currentMonitor.scaleFactor);

  switch (settings.position) {
    case SeelenWegSide.Left:
      hitboxRect.right = hitboxRect.left + size;
      webviewRect.right = Math.min(wa.right, hitboxRect.right + buffer);
      break;
    case SeelenWegSide.Right:
      hitboxRect.left = hitboxRect.right - size;
      webviewRect.left = Math.max(wa.left, hitboxRect.left - buffer);
      break;
    case SeelenWegSide.Top:
      hitboxRect.bottom = hitboxRect.top + size;
      webviewRect.bottom = Math.min(wa.bottom, hitboxRect.bottom + buffer);
      break;
    case SeelenWegSide.Bottom:
      hitboxRect.top = hitboxRect.bottom - size;
      webviewRect.top = Math.max(wa.top, hitboxRect.top - buffer);
      break;
  }

  return { hitboxRect, webviewRect };
});

$effect.root(() => {
  $effect(() => {
    locale.set(_settings.value.language);
    dateState.setLang(_settings.value.language);
    dateState.setFormat(_settings.value.dateFormat);
    dateState.setSecondsOnHover(_settings.value.secondsOnHover);
  });
});

export const fullSettings = {
  get value() {
    return _settings.value;
  },
};

class SettingsState {
  popupAlignX = $derived.by(() => {
    switch (settings.position) {
      case SeelenWegSide.Left:
        return Alignment.Start;
      case SeelenWegSide.Right:
        return Alignment.End;
      default:
        return Alignment.Center;
    }
  });

  popupAlignY = $derived.by(() => {
    switch (settings.position) {
      case SeelenWegSide.Bottom:
        return Alignment.End;
      case SeelenWegSide.Top:
        return Alignment.Start;
      default:
        return Alignment.Center;
    }
  });

  tooltipOrigin = $derived.by(() => {
    const origin: { x: number | null; y: number | null } = { x: null, y: null };
    const rect = settingsState.widgetRect.hitboxRect;
    switch (settingsState.position) {
      case SeelenWegSide.Left:
        origin.x = rect.right;
        break;
      case SeelenWegSide.Right:
        origin.x = rect.left;
        break;
      case SeelenWegSide.Top:
        origin.y = rect.bottom;
        break;
      case SeelenWegSide.Bottom:
        origin.y = rect.top;
        break;
    }
    return origin;
  });

  get isReady() {
    return isWidgetReady;
  }

  set isReady(v: boolean) {
    isWidgetReady = v;
  }

  get all() {
    return _settings.value;
  }

  get allByWidget() {
    return _settings.value.byWidget;
  }

  get value() {
    return settings;
  }

  get position(): SeelenWegSide {
    return settings.position;
  }

  get hideMode(): HideMode {
    return settings.hideMode;
  }

  get delayToHide(): number {
    return settings.delayToHide;
  }

  get delayToShow(): number {
    return settings.delayToShow;
  }

  get showOnShellFocus(): boolean {
    return settings.showOnShellFocus;
  }

  get itemSize(): number {
    return settings.size;
  }

  /** hidden by hand, it doesn't come back until the user wants it */
  get isHiddenByUser(): boolean {
    return settings.hidden;
  }

  /** the dock is also the toolbar */
  get isSingleBar(): boolean {
    return isSingleBar(settings);
  }

  get widgetRect() {
    return widgetRect;
  }

  /** the toolbar is between the dock and its edge of the screen */
  get isToolbarOnSameSide(): boolean {
    return toolbarSide !== null && `${toolbarSide}` === `${settings.position}`;
  }

  get isPreviewWidgetEnabled(): boolean {
    return _isPreviewWidgetEnabled;
  }
}

export const settingsState = new SettingsState();

export function isHorizontalDock(): boolean {
  const pos = settings.position;
  return pos === SeelenWegSide.Top || pos === SeelenWegSide.Bottom;
}

async function updateWidgetPosition() {
  const { hitboxRect, webviewRect } = widgetRect;
  const isTouch = isTouchPrimary.value;
  const hideMode = settings.hideMode;
  const position = settings.position;
  const isHiddenByUser = settings.hidden;
  const isReady = settingsState.isReady;

  await Widget.self.setPosition(webviewRect);

  if (!isReady) {
    return;
  }

  if (!isHiddenByUser && (hideMode === HideMode.Never || isTouch)) {
    await invoke(SeelenCommand.RegisterAppBar, {
      rect: hitboxRect,
      edge: position as any,
    });
  } else {
    await invoke(SeelenCommand.UnregisterAppBar);
  }
}

Widget.self.attachPosition();
Widget.self.preReadyTasks.push(rootEffectAsync(updateWidgetPosition));

$effect.root(() => {
  $effect(() => {
    const { size, padding, margin, spaceBetweenItems } = settings;
    const sheet = new RuntimeStyleSheet("@config/weg");
    sheet.addVariable("--config-margin", `${margin}px`);
    sheet.addVariable("--config-padding", `${padding}px`);
    sheet.addVariable("--config-item-size", `${size}px`);
    sheet.addVariable("--config-space-between-items", `${spaceBetweenItems}px`);
    sheet.applyToDocument();
  });

  $effect(() => {
    if (isTouchPrimary.value) return;

    let unlisten: (() => void) | null = null;
    declareDocumentAsLayeredHitbox({
      getPhysicalRect: () => {
        const r = widgetRect.webviewRect;
        return { x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top };
      },
    }).then((unlistenFn) => {
      unlisten = unlistenFn;
    });

    return () => {
      unlisten?.();
    };
  });
});
