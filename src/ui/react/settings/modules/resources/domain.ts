export type TargetVersion = [number, number, number];

/** Whether a resource was made for an `older` or `newer` version than the one of the app. */
export function compareTargetVersion(
  target: TargetVersion | null | undefined,
  appVersion: string,
): "same" | "older" | "newer" {
  if (!target) return "same";
  const app = appVersion.split(".").map(Number);
  for (const [index, part] of target.entries()) {
    const diff = part - (app[index] ?? 0);
    if (diff !== 0) return diff < 0 ? "older" : "newer";
  }
  return "same";
}
