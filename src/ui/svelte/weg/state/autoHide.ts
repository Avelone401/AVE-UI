import { SeelenWegSide } from "@seelen-ui/lib/types";
import type { FocusedApp, Rect, WidgetDebugInfo } from "@seelen-ui/lib/types";

const START_MENU_PROGRAMS = ["SearchHost.exe", "StartMenuExperienceHost.exe"];
const APPS_MENU_WIDGET = "@seelen/apps-menu";
const DESKTOP_CLASSES = ["Progman", "WorkerW"];

/** How close to the edge of the screen the mouse has to be, in physical pixels. */
const EDGE_THRESHOLD = 2;

/** A stretch of an edge of the screen, in physical pixels. */
export interface EdgeSpan {
  start: number;
  end: number;
}

type Foreground = Pick<FocusedApp, "id" | "exe" | "class">;

/** The start menu or the search of the system, or our apps menu. */
export function isStartMenu(
  foreground: Foreground,
  widgets: Pick<WidgetDebugInfo, "widgetId" | "webviewWindowId">[],
): boolean {
  return START_MENU_PROGRAMS.some((program) => foreground.exe?.endsWith(`\\${program}`)) ||
    widgets.some((w) => w.widgetId === APPS_MENU_WIDGET && w.webviewWindowId === foreground.id);
}

export function isDesktop(foreground: Foreground): boolean {
  return DESKTOP_CLASSES.includes(foreground.class);
}

/** `span` is the only part of the edge that counts, `null` for the whole edge. */
export function isMouseOnEdge(
  mouse: { x: number; y: number },
  screen: Rect,
  side: SeelenWegSide,
  span: EdgeSpan | null,
): boolean {
  const across = isHorizontal(side) ? mouse.y : mouse.x;
  return isInSpan(mouse, screen, side, span) && Math.abs(across - edgePosition(screen, side)) <= EDGE_THRESHOLD;
}

/**
 * Over the dock or on the way to it from its edge of the screen, the toolbar can be between them.
 * `span` is the part of the edge that the dock takes, `null` for the whole edge.
 */
export function isMouseOverDock(
  mouse: { x: number; y: number },
  screen: Rect,
  side: SeelenWegSide,
  dock: Rect,
  span: EdgeSpan | null,
): boolean {
  if (!isInSpan(mouse, screen, side, span)) return false;
  switch (side) {
    case SeelenWegSide.Left:
      return mouse.x < dock.right;
    case SeelenWegSide.Right:
      return mouse.x >= dock.left;
    case SeelenWegSide.Top:
      return mouse.y < dock.bottom;
    case SeelenWegSide.Bottom:
      return mouse.y >= dock.top;
  }
}

function isHorizontal(side: SeelenWegSide): boolean {
  return side === SeelenWegSide.Top || side === SeelenWegSide.Bottom;
}

function isInSpan(
  mouse: { x: number; y: number },
  screen: Rect,
  side: SeelenWegSide,
  span: EdgeSpan | null,
): boolean {
  // another screen can start on the next pixel
  const isOnScreen = mouse.x >= screen.left && mouse.x < screen.right &&
    mouse.y >= screen.top && mouse.y < screen.bottom;
  const along = isHorizontal(side) ? mouse.x : mouse.y;
  return isOnScreen && (!span || (along >= span.start && along <= span.end));
}

function edgePosition(screen: Rect, side: SeelenWegSide): number {
  switch (side) {
    case SeelenWegSide.Left:
      return screen.left;
    case SeelenWegSide.Right:
      return screen.right - 1;
    case SeelenWegSide.Top:
      return screen.top;
    case SeelenWegSide.Bottom:
      return screen.bottom - 1;
  }
}
