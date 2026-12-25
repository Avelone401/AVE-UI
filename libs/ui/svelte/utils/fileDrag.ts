import { Widget } from "@seelen-ui/lib";
import type { Attachment } from "svelte/attachments";
import { StayDetector } from "../../utils/stayDetector.ts";

// A file dragged from another app doesn't send pointer events nor updates `:hover`, only the drag
// events arrive.

const handlers = new Map<Element, () => void>();
const detector = new StayDetector<Element>((element) => handlers.get(element)?.());

document.addEventListener("dragover", (e) => detector.over(findTarget(e.target as Element | null)));
document.addEventListener("drop", () => detector.leave());
document.addEventListener("dragleave", (e) => {
  // also sent when going from one element to another one
  if (!e.relatedTarget) detector.leave();
});

function findTarget(element: Element | null): Element | null {
  while (element && !handlers.has(element)) {
    element = element.parentElement;
  }
  return element;
}

/** Calls the handler when a file is dragged over the element and stays there. */
export function onFileStay(handler: () => void): Attachment<HTMLElement> {
  return (element) => {
    handlers.set(element, handler);
    return () => handlers.delete(element);
  };
}

export function isFileOver(element: Element): boolean {
  return detector.isOver(element);
}

interface HostWebview {
  postMessageWithAdditionalObjects(message: string, objects: ArrayLike<File>): void;
}

/** Calls the handler with the paths of the files dropped anywhere on the page. */
export function onFilesDropped(handler: (paths: string[]) => void): void {
  document.addEventListener("dragover", (e) => {
    if (!e.dataTransfer?.types.includes("Files")) return;
    e.preventDefault();
    // Never as a move, the app where the file comes from would delete it.
    const allowed = e.dataTransfer.effectAllowed.toLowerCase();
    e.dataTransfer.dropEffect = /link|all/.test(allowed) ? "link" : allowed.includes("copy") ? "copy" : "none";
  });

  document.addEventListener("drop", (e) => {
    const files = e.dataTransfer?.files;
    if (!files?.length) return;
    e.preventDefault();
    // A page isn't told where the files are, the host resolves them and sends the event below.
    const { webview } = (globalThis as unknown as { chrome: { webview: HostWebview } }).chrome;
    webview.postMessageWithAdditionalObjects("files", files);
  });

  Widget.self.webview.listen<string[]>("hidden::files-dropped", ({ payload }) => handler(payload)).catch(console.error);
}
