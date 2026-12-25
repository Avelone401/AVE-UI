import { Alignment, type Frame, type PhysicalMonitor } from "@seelen-ui/types";
import { invoke, subscribe } from "../../handlers/mod.ts";
import { SeelenCommand } from "../../handlers/commands.ts";
import { SeelenEvent } from "../../handlers/events.ts";

interface Point {
  x: number;
  y: number;
}

interface args {
  frame: Frame;
  originX?: Alignment | null;
  originY?: Alignment | null;
}

export const monitors = {
  value: [] as PhysicalMonitor[],
};

export async function initMonitorsState(): Promise<void> {
  monitors.value = await invoke(SeelenCommand.SystemGetMonitors);
  subscribe(SeelenEvent.SystemMonitorsChanged, ({ payload }) => {
    monitors.value = payload;
  });
}

/** Monitor where the point is, or the nearest one if it is out of all of them. */
function monitorAt({ x, y }: Point): PhysicalMonitor | undefined {
  const distanceTo = ({ rect }: PhysicalMonitor): number =>
    Math.hypot(
      Math.max(rect.left - x, 0, x - (rect.right - 1)),
      Math.max(rect.top - y, 0, y - (rect.bottom - 1)),
    );
  return monitors.value.toSorted((a, b) => distanceTo(a) - distanceTo(b))[0];
}

export function adjustPositionByPlacement({
  frame: { x, y, width, height },
  originX,
  originY,
}: args): Frame {
  const anchor = { x, y };

  if (originX === Alignment.Center) {
    x -= width / 2;
  } else if (originX === Alignment.End) {
    x -= width;
  }

  if (originY === Alignment.Center) {
    y -= height / 2;
  } else if (originY === Alignment.End) {
    y -= height;
  }

  const newFrame = fitIntoMonitor({ x, y, width, height }, anchor);
  return {
    x: Math.round(newFrame.x),
    y: Math.round(newFrame.y),
    width: Math.round(newFrame.width),
    height: Math.round(newFrame.height),
  };
}

export function centerOf({ x, y, width, height }: Frame): Point {
  return { x: x + width / 2, y: y + height / 2 };
}

/**
 * Moves the frame so it doesn't overflow its monitor, which is the one of the anchor: near an edge
 * the corner of the frame can already be on the next monitor.
 */
export function fitIntoMonitor({ x, y, width, height }: Frame, anchor: Point = { x, y }): Frame {
  const monitor = monitorAt(anchor);
  if (monitor) {
    width = Math.min(width, monitor.rect.right - monitor.rect.left);
    height = Math.min(height, monitor.rect.bottom - monitor.rect.top);

    const x2 = x + width;
    const y2 = y + height;

    // check left edge
    if (x < monitor.rect.left) {
      x = monitor.rect.left;
    }

    // check top edge
    if (y < monitor.rect.top) {
      y = monitor.rect.top;
    }

    // check right edge
    if (x2 > monitor.rect.right) {
      x = monitor.rect.right - width;
    }

    // check bottom edge
    if (y2 > monitor.rect.bottom) {
      y = monitor.rect.bottom - height;
    }
  }

  return {
    x,
    y,
    width,
    height,
  };
}
