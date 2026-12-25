interface Source<T> {
  /** Resolves when the changes are already being heard, with the function to stop it. */
  subscribe: (cb: (value: T) => void) => Promise<() => void>;
  load: () => Promise<T>;
  onValue: (value: T) => void;
  onError: (error: unknown) => void;
}

/**
 * Says the current value and its changes, without losing the ones that happen between asking for the
 * value and hearing the changes.
 */
export async function follow<T>({ subscribe, load, onValue, onError }: Source<T>): Promise<() => void> {
  let changed = false;
  let stopped = false;

  const unsubscribe = await subscribe((value) => {
    changed = true;
    if (!stopped) onValue(value);
  });

  load().then(
    // what a change said meanwhile is newer
    (value) => !changed && !stopped && onValue(value),
    (error) => !stopped && onError(error),
  );

  return () => {
    stopped = true;
    unsubscribe();
  };
}
