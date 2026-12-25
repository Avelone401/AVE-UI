import type { Alignment, FancyToolbarSide, WidgetId } from "@seelen-ui/lib/types";
import { getContext, setContext } from "svelte";

const KEY = Symbol("bar-item-host");

/** What the items of the toolbar need from the bar that shows them: the toolbar, or the dock in its place. */
export interface BarItemHost {
  /** side of the screen where the bar is */
  readonly position: FancyToolbarSide;
  readonly popupAlignY: Alignment;
  readonly tooltipY: number | null;
  readonly userSourceName: string | undefined;
  /** the items are written with the texts of the toolbar */
  readonly t: (key: string, vars?: Record<string, string>) => string;
  triggerWidget(widgetId: WidgetId, itemId: string): void;
  /** without it, the menu of the bar is opened over the items too */
  openItemMenu?(itemId: string): void;
}

export function setBarItemHost(host: BarItemHost): void {
  setContext(KEY, host);
}

export function getBarItemHost(): BarItemHost {
  return getContext(KEY);
}
