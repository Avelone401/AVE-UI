export type Clock = "24h" | "12h";

/** Pieces of a moment.js format: the texts between brackets, the tokens and what is between them. */
const PIECES = /\[[^\]]*\]|([a-z])\1*|[^a-z[]+|\[/gi;

const isHour24 = (piece: string) => /^(H+|k+)$/.test(piece);
const isHour12 = (piece: string) => /^h+$/.test(piece);
const isTime = (piece: string) => /^(H+|h+|k+|m+|s+|S+)$/.test(piece);
const isMinute = (piece: string) => /^m+$/.test(piece);
const isSecond = (piece: string) => /^s+$/.test(piece);
/** If `index` is the end of `LT`, the time as each language writes it (`LTS` has the seconds). */
const isShortTime = (_piece: string, index: number, pieces: string[]) =>
  pieces[index] === "T" && pieces[index - 1] === "L";
const isMeridiem = (piece: string) => /^a+$/i.test(piece);

/** Clock used by a moment.js format, `null` if it doesn't show the hour. */
export function clockOf(format: string): Clock | null {
  for (const piece of piecesOf(format)) {
    if (isHour24(piece)) return "24h";
    if (isHour12(piece)) return "12h";
  }
  return null;
}

/** The same format with the other clock, the date and the order of its parts don't change. */
export function withClock(format: string, clock: Clock): string {
  const current = clockOf(format);
  if (!current || current === clock) {
    return format;
  }
  return clock === "12h" ? to12h(piecesOf(format)) : to24h(piecesOf(format));
}

export function showsSeconds(format: string): boolean {
  return piecesOf(format).some((piece, index, pieces) =>
    isSecond(piece) || (piece === "S" && isShortTime(piece, index - 1, pieces))
  );
}

/** The same format with the seconds, if it shows the minutes. */
export function withSeconds(format: string): string {
  if (showsSeconds(format)) {
    return format;
  }
  const pieces = piecesOf(format);
  const minutes = pieces.findIndex(isMinute);
  if (minutes !== -1) {
    const [hour = "", between = ""] = pieces.slice(Math.max(minutes - 2, 0), minutes);
    const isSeparator = (isHour24(hour) || isHour12(hour)) && /^[^a-z[]+$/i.test(between);
    pieces.splice(minutes + 1, 0, isSeparator ? between : ":", "ss");
  } else {
    const shortTime = pieces.findIndex(isShortTime);
    if (shortTime !== -1) {
      pieces.splice(shortTime + 1, 0, "S");
    }
  }
  return pieces.join("");
}

/** Extracts only the time portion from a moment.js format (e.g. "D MMM ddd, HH:mm" -> "HH:mm"). */
export function timeOnly(format: string): string {
  const pieces = piecesOf(format);
  const isTimePiece = (piece: string, index: number) =>
    isTime(piece) ||
    isMeridiem(piece) ||
    (piece === "L" && (pieces[index + 1] === "T" || pieces[index + 1] === "TS")) ||
    (piece === "T" && pieces[index - 1] === "L") ||
    (piece === "TS" && pieces[index - 1] === "L") ||
    (piece === "S" && index >= 2 && pieces[index - 1] === "T" && pieces[index - 2] === "L");

  const indices = pieces
    .map((piece, index) => (isTimePiece(piece, index) ? index : -1))
    .filter((index) => index !== -1);

  if (indices.length === 0) {
    return clockOf(format) === "12h" ? "hh:mm A" : "HH:mm";
  }

  const first = indices[0]!;
  const last = indices[indices.length - 1]!;
  return pieces.slice(first, last + 1).join("").trim();
}

function piecesOf(format: string): string[] {
  return format.match(PIECES) ?? [];
}

function to12h(pieces: string[]): string {
  const result = pieces.map((piece) => (isHour24(piece) ? "h".repeat(piece.length) : piece));
  if (!result.some(isMeridiem)) {
    const end = result.reduce((last, piece, index) => (isTime(piece) ? index : last), 0);
    result.splice(end + 1, 0, " A");
  }
  return result.join("");
}

function to24h(pieces: string[]): string {
  let result = "";
  for (const piece of pieces) {
    if (isMeridiem(piece)) {
      result = result.trimEnd();
    } else {
      result += isHour12(piece) ? piece.toUpperCase() : piece;
    }
  }
  return result.trimStart();
}
