import { HideMode, WegAttentionReveal, WindowAttention } from "@seelen-ui/lib/types";
import { type EdgeSpan, isMouseOnEdge, isMouseOverDock } from "./autoHide.ts";
import { mousePos, virtualDesktops } from "./getters.svelte.ts";
import { dockPopup } from "./popup.svelte.ts";
import { settingsState } from "./settings.svelte.ts";
import { systemState } from "./system.svelte.ts";
import { windowsState } from "./windows.svelte.ts";
import { isThisWebviewFocused, isTouchPrimary } from "libs/ui/svelte/utils";

/** Time a dock brought back by the user stays at least, so they see it even if a window is over it. */
const BROUGHT_BACK_TIME = 1500;

const isSwitchingWorkspace = $derived(virtualDesktops.value.switching);

/** a window shown on this dock asks for attention and the user wants to see it */
const isRevealedByAttention = $derived.by(() => {
  const reveal = settingsState.value.revealOnAttention;
  if (reveal === WegAttentionReveal.Never) return false;

  return windowsState.dockWindows.some((w) =>
    reveal === WegAttentionReveal.WhileFlashing
      ? w.attention === WindowAttention.Flashing
      : w.attention === WindowAttention.Highlighted
  );
});

/** where the dock is along its edge of the screen */
let _dockSpan = $state<EdgeSpan | null>(null);

export function setDockSpan(span: EdgeSpan): void {
  _dockSpan = span;
}

// the user touches the edge to use the toolbar too, so only the part in front of the dock counts
const isMouseOnDockEdge = $derived(
  isMouseOnEdge(
    mousePos.value,
    systemState.currentMonitor.rect,
    settingsState.position,
    settingsState.isToolbarOnSameSide ? _dockSpan : null,
  ),
);

let _hiddenByAutohide = $state(false);

// `:hover` isn't enough: it isn't updated while the user drags a file, nor on the toolbar between the
// dock and the edge
const isMouseOnShownDock = $derived(
  !_hiddenByAutohide &&
    isMouseOverDock(
      mousePos.value,
      systemState.currentMonitor.rect,
      settingsState.position,
      settingsState.widgetRect.hitboxRect,
      _dockSpan,
    ),
);

const isInUse = $derived(
  isThisWebviewFocused.value || dockPopup.isInUse || isMouseOnDockEdge || isMouseOnShownDock,
);

let _isDraggingItem = $state(false);
let _isHandleVisible = $state(false);
let _isMouseOnHandle = $state(false);

export const dockShouldBeHidden = {
  get value() {
    return _hiddenByAutohide;
  },
};

/** What stays of a dock hidden by the user: a small button on its edge of the screen to bring it back. */
export const dockHandle = {
  get isVisible() {
    return _isHandleVisible;
  },
  set isMouseOver(value: boolean) {
    _isMouseOnHandle = value;
  },
};

export function setDockIsDraggingItem(isDragging: boolean): void {
  _isDraggingItem = isDragging;
}

export const dockIsDragging = {
  get value() {
    return _isDraggingItem;
  },
};

$effect.root(() => {
  $effect(() => {
    if (!settingsState.isHiddenByUser) {
      _isHandleVisible = false;
      _isMouseOnHandle = false;
      return;
    }

    // there is no mouse to look for it on touch screens
    const isWanted = isTouchPrimary.value || isMouseOnDockEdge || _isMouseOnHandle;
    const { delayToHide, delayToShow } = settingsState;
    const timeout = setTimeout(() => {
      _isHandleVisible = isWanted;
    }, isWanted ? delayToShow : delayToHide);
    return () => clearTimeout(timeout);
  });
});

$effect.root(() => {
  let timeout: ReturnType<typeof setTimeout> | null = null;
  let wasHiddenByUser = false;

  $effect(() => {
    if (settingsState.isHiddenByUser) {
      wasHiddenByUser = true;
      _hiddenByAutohide = false;
      return;
    }

    if (isSwitchingWorkspace) {
      if (timeout) {
        clearTimeout(timeout);
        timeout = null;
      }
      return;
    }

    const { delayToHide, delayToShow, hideMode } = settingsState;

    let hidden = false;
    let flush = false;

    switch (hideMode) {
      case HideMode.Never:
        hidden = false;
        flush = true;
        break;
      case HideMode.Always:
        hidden = !isTouchPrimary.value && !isInUse;
        flush = isTouchPrimary.value;
        break;
      case HideMode.OnOverlap:
        hidden = !isTouchPrimary.value && windowsState.isDockOverlapped && !isInUse;
        flush = isTouchPrimary.value;
        break;
    }

    if (_isDraggingItem) {
      hidden = false;
      flush = true;
    }

    if (hidden && isRevealedByAttention) {
      hidden = false;
    }

    if (hidden) {
      timeout = setTimeout(() => {
        _hiddenByAutohide = true;
      }, wasHiddenByUser ? Math.max(delayToHide, BROUGHT_BACK_TIME) : delayToHide);
    } else {
      if (flush) {
        _hiddenByAutohide = false;
      } else {
        timeout = setTimeout(() => {
          _hiddenByAutohide = false;
        }, delayToShow);
      }
    }
    wasHiddenByUser = false;

    return () => {
      if (timeout) {
        clearTimeout(timeout);
        timeout = null;
      }
    };
  });
});
