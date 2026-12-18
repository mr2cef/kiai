// Generated color themes (ADR 0006).
//
// A seed drives a small random generator. The randomness only picks *where* in
// color space the theme sits; the rules below keep every result calm and
// readable:
//
// - Everything is chosen in OKLCH, where equal steps in lightness look equal.
// - One base hue tints all neutrals very slightly (chroma ≤ 0.02), so the
//   surfaces feel related without looking colored.
// - The accent sits on a classic harmony to the base hue (analogous,
//   split-complementary or complementary) and stays muted (chroma ≤ 0.13).
// - Grade colors keep their meaning (blue = brilliant … red = blunder) but are
//   pulled a little toward the base hue and share one chroma, so they belong
//   to the same family.
// - Text and accents are lightness-corrected until they meet WCAG contrast
//   (4.5:1 for text, 3:1 for markers); colors are fitted into sRGB by lowering
//   chroma, never by clipping.

import type { Grade } from "../types";

export type Mode = "light" | "dark";

export type Palette = {
  seed: number;
  mode: Mode;
  /** CSS custom properties, without the leading `--`. */
  tokens: Record<string, string>;
  grades: Record<Grade, string>;
};

// ---------------------------------------------------------------- random

/** mulberry32: tiny, fast, good enough for picking colors. */
export function random(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// ---------------------------------------------------------------- color math

type Lch = { l: number; c: number; h: number };
type Rgb = [number, number, number];

function lchToLinear({ l, c, h }: Lch): Rgb {
  const hr = (h * Math.PI) / 180;
  const a = c * Math.cos(hr);
  const b = c * Math.sin(hr);
  const l_ = (l + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m_ = (l - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s_ = (l - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [
    4.0767416621 * l_ - 3.3077115913 * m_ + 0.2309699292 * s_,
    -1.2684380046 * l_ + 2.6097574011 * m_ - 0.3413193965 * s_,
    -0.0041960863 * l_ - 0.7034186147 * m_ + 1.707614701 * s_,
  ];
}

const inGamut = (rgb: Rgb) => rgb.every((v) => v >= -1e-4 && v <= 1 + 1e-4);

/** Lowers chroma until the color fits into sRGB. */
function fit(c: Lch): Lch {
  if (inGamut(lchToLinear(c))) return c;
  let lo = 0;
  let hi = c.c;
  for (let i = 0; i < 24; i++) {
    const mid = (lo + hi) / 2;
    if (inGamut(lchToLinear({ ...c, c: mid }))) lo = mid;
    else hi = mid;
  }
  return { ...c, c: lo };
}

const encode = (v: number) =>
  v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055;

export function toHex(c: Lch): string {
  return (
    "#" +
    lchToLinear(fit(c))
      .map((v) =>
        Math.round(Math.min(1, Math.max(0, encode(v))) * 255)
          .toString(16)
          .padStart(2, "0"),
      )
      .join("")
  );
}

/** WCAG relative luminance of a `#rrggbb` color. */
export function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const v = parseInt(hex.slice(i, i + 2), 16) / 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

/** Moves lightness away from `bg` until the color reaches `min` contrast. */
function readable(c: Lch, bg: string, min: number, mode: Mode): string {
  const step = mode === "dark" ? 0.01 : -0.01;
  let x = c;
  for (let i = 0; i < 80 && contrast(toHex(x), bg) < min; i++) {
    x = { ...x, l: Math.min(0.99, Math.max(0.01, x.l + step)) };
  }
  return toHex(x);
}

// ---------------------------------------------------------------- theme

const wrap = (h: number) => ((h % 360) + 360) % 360;
/** Shortest signed angle from a to b. */
const turn = (a: number, b: number) => ((b - a + 540) % 360) - 180;
const between = (r: () => number, lo: number, hi: number) =>
  lo + r() * (hi - lo);

/** Meaning of each grade as a hue anchor (OKLCH degrees). */
const GRADE_HUE: Record<Grade, number> = {
  brilliant: 245,
  excellent: 155,
  good: 125,
  inaccuracy: 85,
  mistake: 50,
  blunder: 25,
};

/** Light grades are lighter, bad ones darker: readable without hue too. */
const GRADE_LIGHT: Record<Mode, Record<Grade, number>> = {
  dark: {
    brilliant: 0.8,
    excellent: 0.8,
    good: 0.78,
    inaccuracy: 0.82,
    mistake: 0.72,
    blunder: 0.65,
  },
  light: {
    brilliant: 0.54,
    excellent: 0.56,
    good: 0.6,
    inaccuracy: 0.7,
    mistake: 0.6,
    blunder: 0.49,
  },
};

const HARMONIES = [
  { name: "analogous", offsets: [-35, 35] },
  { name: "split", offsets: [150, -150] },
  { name: "complement", offsets: [180] },
  { name: "triad", offsets: [120, -120] },
];

export function palette(seed: number, mode: Mode): Palette {
  const r = random(seed);
  const base = r() * 360;
  const harmony = HARMONIES[Math.floor(r() * HARMONIES.length)];
  const accentHue = wrap(
    base +
      harmony.offsets[Math.floor(r() * harmony.offsets.length)] +
      between(r, -8, 8),
  );
  const dark = mode === "dark";
  // Light grounds show a tint much more than dark ones.
  const tint = between(r, 0.006, 0.02) * (dark ? 1 : 0.55);
  const accentChroma = between(r, 0.05, 0.1);
  const gradeChroma = between(r, 0.09, 0.12) * (dark ? 1 : 1.25);
  const pull = between(r, 0.08, 0.2);
  // Dark themes may sit a little lower or higher; light ones stay papery.
  const depth =
    mode === "dark" ? between(r, -0.02, 0.025) : between(r, -0.01, 0.01);

  const n = (l: number, c = tint) => toHex({ l, c, h: base });

  const bg = n(dark ? 0.205 + depth : 0.965 + depth);
  const tokens: Record<string, string> = {
    bg,
    surface: n(dark ? 0.23 + depth : 0.985 + depth / 2),
    raised: n(dark ? 0.27 + depth : 0.93 + depth),
    sunken: n(dark ? 0.18 + depth : 0.945 + depth),
    line: n(dark ? 0.315 + depth : 0.88, tint * 1.2),
    "line-strong": n(dark ? 0.395 + depth : 0.8, tint * 1.2),
    text: readable({ l: dark ? 0.94 : 0.2, c: tint, h: base }, bg, 12, mode),
    "text-2": readable(
      { l: dark ? 0.78 : 0.42, c: tint, h: base },
      bg,
      7,
      mode,
    ),
    "text-3": readable(
      { l: dark ? 0.66 : 0.52, c: tint, h: base },
      bg,
      4.5,
      mode,
    ),
  };

  const accent = readable(
    { l: dark ? 0.76 : 0.48, c: accentChroma, h: accentHue },
    bg,
    4.5,
    mode,
  );
  tokens.accent = accent;
  tokens["accent-soft"] = toHex({
    l: dark ? 0.3 + depth : 0.92,
    c: accentChroma * 0.35,
    h: accentHue,
  });
  // Filled buttons: a dusty mid tone, never a bright candy color.
  const fill = toHex({ l: dark ? 0.7 : 0.45, c: accentChroma, h: accentHue });
  tokens["accent-fill"] = fill;
  // Text on it: whichever of the extremes reads better.
  const ink = n(0.16);
  const paper = n(0.985);
  tokens["on-accent"] =
    contrast(ink, fill) >= contrast(paper, fill) ? ink : paper;

  const grades = {} as Record<Grade, string>;
  for (const g of Object.keys(GRADE_HUE) as Grade[]) {
    const h = wrap(GRADE_HUE[g] + turn(GRADE_HUE[g], base) * pull);
    grades[g] = readable(
      { l: GRADE_LIGHT[mode][g], c: gradeChroma, h },
      bg,
      3,
      mode,
    );
    tokens[`grade-${g}`] = grades[g];
  }
  tokens.danger = grades.blunder;

  return { seed, mode, tokens, grades };
}

/** The seed the app ships with (picked by eye from many). */
export const DEFAULT_SEED = 3;

export function newSeed(): number {
  return Math.floor(Math.random() * 2 ** 31);
}
