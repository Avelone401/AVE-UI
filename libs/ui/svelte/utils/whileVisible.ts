interface Visibility {
  readonly visible: boolean;
  onVisibilityChange(cb: (visible: boolean) => void): () => void;
}

/**
 * Keeps something running only while the widget can be seen, e.g. what costs energy.
 *
 * @param start resolves with the function that stops it
 * @returns the function that ends it for good
 */
export function whileVisible(widget: Visibility, start: () => Promise<() => unknown>): () => void {
  let running: Promise<() => unknown> | null = null;

  const update = (visible: boolean) => {
    if (visible === !!running) return;

    if (visible) {
      running = start();
      running.catch(console.error);
    } else {
      running?.then((stop) => stop()).catch(() => {});
      running = null;
    }
  };

  update(widget.visible);
  const unlisten = widget.onVisibilityChange(update);

  return () => {
    unlisten();
    update(false);
  };
}
