/**
 * Gives an AVE look (`src/static/themes/ave-*`) the accent color of the user instead of its own.
 *
 * The color is only made lighter or darker, and only as much as it needs to be readable over the
 * backgrounds of the look.
 */

export type Rgb = [number, number, number];
/** lightness, chroma and hue of a color, where the same lightness looks equally bright on every hue */
type Oklch = [number, number, number];

/** Minimum for texts and for signs that aren't texts, same rules as WCAG AA. */
const TEXT_CONTRAST = 4.5;
const SIGN_CONTRAST = 3;

const TEXT_BACKGROUNDS = ["surface", "elevated", "bar", "hover", "selected"];
const SIGN_BACKGROUNDS = ["surface", "elevated", "bar"];

/** How much darker the accent can be only to have a white text. */
const MAX_CHANGE_FOR_WHITE = 0.08;

const WHITE: Rgb = [255, 255, 255];
const BLACK: Rgb = [0, 0, 0];

/**
 * @param get value of a variable of the look (`--ave-*`), without its prefix
 * @returns the variables to replace, `null` if there is no look
 */
export function lookAccent(accent: Rgb, get: (variable: string) => string): Record<string, string> | null {
  const signBackgrounds = SIGN_BACKGROUNDS.flatMap((name) => parseColors(get(name)));
  const textBackgrounds = TEXT_BACKGROUNDS.flatMap((name) => parseColors(get(name)));
  if (signBackgrounds.length === 0) {
    return null;
  }
  // some looks have another color for the text of their buttons
  if (get("button-text-hover") === get("accent-text")) {
    textBackgrounds.push(...parseColors(get("button")));
  }

  const color = toOklch(accent);
  const isSign: Need = { backgrounds: signBackgrounds, min: SIGN_CONTRAST };

  let fill = findReadable(color, [isSign]);
  // one of both is always readable
  let onFill = contrast(WHITE, toRgb(fill)) > contrast(BLACK, toRgb(fill)) ? WHITE : BLACK;
  if (onFill === BLACK) {
    // the tones in the middle look better with white
    const needs: Need[] = [isSign, { backgrounds: [WHITE], min: TEXT_CONTRAST }];
    const darker = findReadable(color, needs);
    if (readability(needs, darker) >= 1 && fill[0] - darker[0] <= MAX_CHANGE_FOR_WHITE) {
      [fill, onFill] = [darker, WHITE];
    }
  }
  const awayFromText = onFill === WHITE ? -0.05 : 0.05;

  const tone = (lightness: number, chroma = 1): string => {
    const [l, c, h] = fill;
    return toHex(toRgb([clamp(l + lightness), c * chroma, h]));
  };

  return {
    accent: tone(0),
    "accent-fill": tone(0),
    "accent-hover": tone(awayFromText),
    "accent-text": toHex(toRgb(findReadable(color, [{ backgrounds: textBackgrounds, min: TEXT_CONTRAST }]))),
    "on-accent": toHex(onFill),
    mark: tone(0),
    progress: tone(0),
    "accent-light": tone(0.17),
    "accent-soft": tone(0.16, 0.7),
    "accent-dim": tone(0.06, 0.5),
    "accent-shade": tone(-0.15),
    "accent-deep": tone(-0.25),
  };
}

interface Need {
  backgrounds: Rgb[];
  min: number;
}

/** The closest lightness that can be read over all the backgrounds. */
function findReadable([l, c, h]: Oklch, needs: Need[]): Oklch {
  let best: Oklch = [l, c, h];
  let highest = 0;
  for (let step = 0; step <= 100; step++) {
    for (const lightness of [l - step / 100, l + step / 100]) {
      if (lightness < 0 || lightness > 1) continue;
      const color: Oklch = [lightness, c, h];
      const current = readability(needs, color);
      if (current >= 1) return color;
      if (current > highest) {
        best = color;
        highest = current;
      }
    }
  }
  return best;
}

/** From 1 the color can be read over all the backgrounds. */
function readability(needs: Need[], color: Oklch): number {
  const rgb = toRgb(color);
  return Math.min(
    ...needs.flatMap(({ backgrounds, min }) => backgrounds.map((background) => contrast(rgb, background) / min)),
  );
}

/** All the colors inside of a value, a gradient has more than one. */
export function parseColors(value: string): Rgb[] {
  return [...value.matchAll(/#([\da-f]{2})([\da-f]{2})([\da-f]{2})/gi)].map(
    ([, r, g, b]) => [parseInt(r!, 16), parseInt(g!, 16), parseInt(b!, 16)],
  );
}

function toHex(color: Rgb): string {
  return "#" + color.map((channel) => channel.toString(16).padStart(2, "0")).join("");
}

export function contrast(a: Rgb, b: Rgb): number {
  const [low, high] = [luminance(a), luminance(b)].sort((x, y) => x - y) as [number, number];
  return (high + 0.05) / (low + 0.05);
}

function luminance(color: Rgb): number {
  const [r, g, b] = color.map(toLinear) as Rgb;
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function toLinear(channel: number): number {
  const value = channel / 255;
  return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
}

function fromLinear(value: number): number {
  const channel = value <= 0.0031308 ? value * 12.92 : 1.055 * value ** (1 / 2.4) - 0.055;
  return Math.round(clamp(channel) * 255);
}

function clamp(value: number): number {
  return Math.min(1, Math.max(0, value));
}

// https://bottosson.github.io/posts/oklab/
function toOklch(color: Rgb): Oklch {
  const [r, g, b] = color.map(toLinear) as Rgb;
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);

  const lightness = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
  const greenRed = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const blueYellow = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return [lightness, Math.hypot(greenRed, blueYellow), Math.atan2(blueYellow, greenRed)];
}

/** Not every tone can be shown as vivid as the original, it loses only the chroma that it has to. */
function toRgb([l, c, h]: Oklch): Rgb {
  let [low, high] = [0, c];
  if (isVisible(toLinearRgb([l, c, h]))) {
    low = c;
  }
  while (high - low > 0.001) {
    const middle = (low + high) / 2;
    if (isVisible(toLinearRgb([l, middle, h]))) low = middle;
    else high = middle;
  }
  return toLinearRgb([l, low, h]).map(fromLinear) as Rgb;
}

function isVisible(linear: Rgb): boolean {
  return linear.every((channel) => channel >= -0.0001 && channel <= 1.0001);
}

function toLinearRgb([lightness, chroma, h]: Oklch): Rgb {
  const greenRed = chroma * Math.cos(h);
  const blueYellow = chroma * Math.sin(h);
  const l = (lightness + 0.3963377774 * greenRed + 0.2158037573 * blueYellow) ** 3;
  const m = (lightness - 0.1055613458 * greenRed - 0.0638541728 * blueYellow) ** 3;
  const s = (lightness - 0.0894841775 * greenRed - 1.291485548 * blueYellow) ** 3;
  return [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ];
}
