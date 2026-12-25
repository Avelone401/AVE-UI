import { Widget } from "@seelen-ui/lib";
import type { Attachment } from "svelte/attachments";

/**
 * Gives to a popup the height that its monitor has, as `--available-height`. The window of a popup takes the
 * size of its content, so the limit of that content can't come from the window.
 */
export const withAvailableHeight: Attachment<HTMLElement> = (popup) => {
  const update = () => popup.style.setProperty("--available-height", `${screen.availHeight}px`);
  update();
  return Widget.getCurrent().onFrameChange(update);
};
