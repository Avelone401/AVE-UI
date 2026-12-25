/**
 * The level of each one of the bars, from the levels of the bands of the sound.
 *
 * With fewer bars than bands each bar shows its loudest band, so a single instrument is not lost.
 * With more bars, the ones between two bands go from one to the other.
 */
export function toBars(bands: number[], count: number): number[] {
  if (bands.length === 0) {
    return Array(count).fill(0);
  }
  if (count <= bands.length) {
    const firstBand = (bar: number) => Math.floor((bar * bands.length) / count);
    return Array.from({ length: count }, (_, bar) => Math.max(...bands.slice(firstBand(bar), firstBand(bar + 1))));
  }
  return Array.from({ length: count }, (_, bar) => {
    const place = (bar * (bands.length - 1)) / (count - 1);
    const from = bands[Math.floor(place)]!;
    const to = bands[Math.ceil(place)]!;
    return from + (to - from) * (place % 1);
  });
}

/** How many bars of the same size enter in the width, what is left over is shared by both sides. */
export function layoutBars(width: number, bar: number, gap: number): { count: number; start: number } {
  const count = Math.floor((width + gap) / (bar + gap));
  if (count <= 0) {
    return { count: 0, start: 0 };
  }
  const used = count * (bar + gap) - gap;
  return { count, start: Math.floor((width - used) / 2) };
}
