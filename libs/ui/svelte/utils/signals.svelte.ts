import { SeelenEvent, subscribe, Widget } from "@seelen-ui/lib";
import type { WindowIdentity } from "@seelen-ui/lib/types";

let _isThisWebviewFocused = $state(false);

/** Opened from this webview while the user is on it. A submenu is owned by its menu, not by the webview. */
const _ownedWindows = new Set<WindowIdentity>();

subscribe(SeelenEvent.GlobalFocusChanged, ({ payload: { id, ownerId } }) => {
  const isOwned = ownerId === Widget.self.windowId || _ownedWindows.has(ownerId);
  _isThisWebviewFocused = isOwned || id === Widget.self.windowId;

  if (isOwned) {
    _ownedWindows.add(id);
  } else if (!_isThisWebviewFocused) {
    _ownedWindows.clear();
  }
});

export const isThisWebviewFocused = {
  get value() {
    return _isThisWebviewFocused;
  },
};

const _pointerQuery = window.matchMedia("(hover: hover) and (pointer: fine)");
let _isTouchPrimary = $state(!_pointerQuery.matches);
_pointerQuery.addEventListener("change", (e) => {
  _isTouchPrimary = !e.matches;
});

export const isTouchPrimary = {
  get value() {
    return _isTouchPrimary;
  },
};
