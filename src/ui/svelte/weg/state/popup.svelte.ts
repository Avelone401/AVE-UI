import { Widget } from "@seelen-ui/lib";
import { type WidgetId, WidgetStatus } from "@seelen-ui/lib/types";
import { WINDOW_PREVIEW_OWNER_EVENT } from "libs/ui/windowPreview.ts";
import { focused, widgetStatuses } from "./getters.svelte.ts";
import { PREVIEW_WIDGET_ID } from "./settings.svelte.ts";

/** Time an opened widget has to take the focus. It never does if the click was to close it. */
const OPENING_TIME = 5000;

let _opened = $state<WidgetId | null>(null);
let openingTimeout: ReturnType<typeof setTimeout> | undefined;

const _isFocused = $derived(
  _opened !== null &&
    widgetStatuses.value.some(({ widgetId, webviewWindowId }) =>
      widgetId === _opened &&
      webviewWindowId !== null &&
      (webviewWindowId === focused.value.id || webviewWindowId === focused.value.ownerId)
    ),
);

/** The first time that a widget is opened its window has to be created, on a busy system that takes a while. */
const _isLoading = $derived(
  widgetStatuses.value.some(({ widgetId, status }) =>
    widgetId === _opened &&
    (status === WidgetStatus.Creating || status === WidgetStatus.Mounting ||
      status === WidgetStatus.Restarting)
  ),
);

/** label of the dock whose window previews are open */
let _previewOwner = $state<string | null>(null);

// it opens by hovering an item, so it never takes the focus
const _isPreviewOpen = $derived(_previewOwner === Widget.self.webview.label);

Widget.self.webview.listen<string | null>(WINDOW_PREVIEW_OWNER_EVENT, ({ payload }) => {
  _previewOwner = payload;
});

/** The last widget opened from this dock, e.g. the calendar, and the previews of its windows. */
export const dockPopup = {
  /** the user is on it, the dock should wait for them */
  get isInUse() {
    return _isFocused || _isPreviewOpen;
  },
  setOpened(id: WidgetId) {
    _opened = id;
    waitForFocus();
  },
};

function waitForFocus() {
  clearTimeout(openingTimeout);
  openingTimeout = setTimeout(() => {
    if (_isFocused || _isLoading) return;
    _opened = null;
  }, OPENING_TIME);
}

$effect.root(() => {
  let wasFocused = false;
  let wasLoading = false;

  // it can't take the focus before it is loaded, its time starts then
  $effect(() => {
    if (!_isLoading && wasLoading) {
      waitForFocus();
    }
    wasLoading = _isLoading;
  });

  // once left it is forgotten, the next time it could be opened from other place
  $effect(() => {
    if (!_isFocused && wasFocused) {
      _opened = null;
    }
    wasFocused = _isFocused;
  });

  // a preview that crashed while it was open doesn't tell that it was closed
  $effect(() => {
    const isReady = widgetStatuses.value.some(({ widgetId, status }) =>
      widgetId === PREVIEW_WIDGET_ID && status === WidgetStatus.Ready
    );
    if (!isReady) {
      _previewOwner = null;
    }
  });
});
