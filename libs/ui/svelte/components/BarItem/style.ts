export function styleToString(style: Record<string, any>): string | null {
  const entries = Object.entries(style);
  if (!entries.length) {
    return null;
  }
  return entries
    .filter(([, v]) => v !== null && v !== undefined)
    .map(([k, v]) => {
      const cssKey = k.replace(/([A-Z])/g, "-$1").toLowerCase();
      return `${cssKey}: ${v}`;
    })
    .join("; ");
}
