/** Ready-made curves: gain in dB of each band, from 31 Hz to 16 kHz. */
export const PRESETS = {
  flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  bass: [6, 5, 4, 2, 0, 0, 0, 0, 0, 0],
  treble: [0, 0, 0, 0, 0, 0, 1, 3, 4, 5],
  voice: [-3, -2, -1, 0, 2, 3, 3, 2, 0, -1],
  rock: [4, 3, 2, 0, -1, -1, 0, 2, 3, 4],
  electronic: [5, 4, 1, 0, -2, 1, 0, 1, 4, 5],
};

export type PresetId = keyof typeof PRESETS;

/** The curve with those gains, or the one of the user. */
export function presetOf(gains: number[]): PresetId | "custom" {
  const ids = Object.keys(PRESETS) as PresetId[];
  return ids.find((id) => PRESETS[id].join() === gains.join()) ?? "custom";
}

export function withGain(gains: number[], band: number, gain: number): number[] {
  return gains.map((current, i) => (i === band ? gain : current));
}

export function bandLabel(hz: number): string {
  return hz < 1000 ? `${hz}` : `${hz / 1000}k`;
}

export function gainLabel(gain: number): string {
  if (gain === 0) return "0";
  return gain > 0 ? `+${gain}` : `−${-gain}`;
}

/** The id of a sound device ends with its GUID, the only thing Equalizer APO knows of it. */
export function isAttached(deviceId: string, attached: string[]): boolean {
  const id = deviceId.toLowerCase();
  return attached.some((guid) => id.endsWith(guid));
}
