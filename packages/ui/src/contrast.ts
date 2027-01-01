/**
 * Colour contrast checks for themes (ADR 0005). They run in CI on the Hearthlight tokens, and on
 * every instance theme when it is loaded, so an operator can't ship an accent that fails.
 */
import type { ColorToken, Theme, ThemeColors } from "./tokens";

/** An sRGB colour with channels from 0 to 255. */
export interface Rgb {
  r: number;
  g: number;
  b: number;
}

/** Parses `#RGB` or `#RRGGBB`. Returns `undefined` for anything else. */
export function parseHex(value: string): Rgb | undefined {
  const match = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(value.trim());
  if (!match?.[1]) return undefined;
  const hex = match[1].length === 3 ? match[1].replace(/./g, (c) => c + c) : match[1];
  return {
    r: parseInt(hex.slice(0, 2), 16),
    g: parseInt(hex.slice(2, 4), 16),
    b: parseInt(hex.slice(4, 6), 16),
  };
}

/** Formats a colour as `#RRGGBB`. */
export function toHex({ r, g, b }: Rgb): string {
  return `#${[r, g, b]
    .map((c) => Math.round(c).toString(16).padStart(2, "0"))
    .join("")
    .toUpperCase()}`;
}

/** One channel, from 0 to 255, as the share of light it gives off. */
export function linear(channel: number): number {
  const s = channel / 255;
  return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
}

/** WCAG relative luminance. */
export function luminance({ r, g, b }: Rgb): number {
  return 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
}

/** WCAG contrast ratio between two colours, from 1 to 21. */
export function contrastRatio(a: Rgb, b: Rgb): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number];
  return (hi + 0.05) / (lo + 0.05);
}

/** One contrast requirement between two tokens. */
export interface ContrastRule {
  fg: ColorToken;
  bg: ColorToken;
  min: number;
  why: string;
}

const grounds = ["bg", "surface", "surface-raised"] as const;
const textSafe = [
  "text-muted",
  "ember",
  "smoke",
  "lantern",
  "faction-town",
  "faction-shadow",
  "faction-wild",
  "danger",
] as const;

/** The contrast rules from the brand book and ADR 0005, which apply to both themes. */
export const contrastRules: readonly ContrastRule[] = [
  ...grounds.map((bg) => ({ fg: "text" as const, bg, min: 7, why: "body text (AAA 1.4.6)" })),
  ...textSafe.flatMap((fg) =>
    grounds.map((bg) => ({ fg, bg, min: 4.5, why: "text-safe colour (AA 1.4.3)" })),
  ),
  { fg: "on-ember", bg: "ember-fill", min: 4.5, why: "text on a filled ember control" },
  { fg: "line-strong", bg: "bg", min: 3, why: "control borders on the room (AA 1.4.11)" },
  ...grounds.map((bg) => ({ fg: "focus" as const, bg, min: 3, why: "focus ring (AAA 2.4.13)" })),
  { fg: "ember-mark", bg: "bg", min: 3, why: "the logo mark" },
];

/** A contrast rule a theme breaks, with a shade that would pass. */
export interface ContrastViolation extends ContrastRule {
  ratio: number;
  suggestion: string;
}

/**
 * Finds the nearest shade of `fg` (mixing toward black or white, whichever gets there first)
 * that reaches `min` against `bg`.
 */
export function suggestShade(fg: Rgb, bg: Rgb, min: number): Rgb {
  const mix = (target: number, t: number): Rgb => ({
    r: fg.r + (target - fg.r) * t,
    g: fg.g + (target - fg.g) * t,
    b: fg.b + (target - fg.b) * t,
  });
  for (let step = 1; step <= 100; step += 1) {
    const t = step / 100;
    for (const target of [0, 255]) {
      const candidate = mix(target, t);
      const rounded = parseHex(toHex(candidate));
      if (rounded && contrastRatio(rounded, bg) >= min) return rounded;
    }
  }
  return luminance(bg) > 0.18 ? { r: 0, g: 0, b: 0 } : { r: 255, g: 255, b: 255 };
}

/** Checks a theme's colours against every contrast rule. An empty list means it passes. */
export function checkContrast(colors: ThemeColors): ContrastViolation[] {
  const violations: ContrastViolation[] = [];
  for (const rule of contrastRules) {
    const fg = parseHex(colors[rule.fg]);
    const bg = parseHex(colors[rule.bg]);
    if (!fg || !bg) {
      violations.push({ ...rule, ratio: 0, suggestion: "a #RRGGBB colour" });
      continue;
    }
    const ratio = contrastRatio(fg, bg);
    if (ratio < rule.min) {
      violations.push({ ...rule, ratio, suggestion: toHex(suggestShade(fg, bg, rule.min)) });
    }
  }
  return violations;
}

/** The least contrast of anything read in a high-contrast theme (AAA 1.4.6). */
const HIGH = 7;
/** The least contrast of the side that stands out most in it. */
const HIGH_SIDE = 12;
/** The least contrast of its lines and rings. */
const HIGH_LINES = 4.5;

/**
 * A theme in high contrast: black and white, with its accents and factions pushed to a shade that reads on them,
 * so an instance keeps its own hues. Nothing glows behind words.
 */
export function highContrast(theme: Theme): Theme {
  const dark = theme.scheme === "dark";
  // The ground nearest the text in brightness is the hardest to read on.
  const [bg, surface, raised] = dark
    ? (["#000000", "#0D0D0D", "#1F1F1F"] as const)
    : (["#FFFFFF", "#FFFFFF", "#EBEBEB"] as const);
  const text = dark ? "#FFFFFF" : "#000000";
  const against = (value: string, ground: string, min: number): string => {
    const [colour, on] = [parseHex(value), parseHex(ground)];
    if (!colour || !on || contrastRatio(colour, on) >= min) return value;
    return toHex(suggestShade(colour, on, min));
  };
  const colors: ThemeColors = { ...theme.colors, bg, surface, "surface-raised": raised, text };
  for (const name of textSafe) colors[name] = against(colors[name], raised, HIGH);
  // Two of the sides are close in hue to someone who sees fewer of them, so they're told apart by brightness.
  const furthest = dark ? "faction-town" : "faction-wild";
  colors[furthest] = against(colors[furthest], raised, HIGH_SIDE);
  for (const name of ["line", "line-strong", "ember-mark"] as const)
    colors[name] = against(colors[name], raised, HIGH_LINES);
  colors.focus = colors.ember;
  colors["ember-fill"] = against(colors["ember-fill"], raised, HIGH);
  colors["on-ember"] = bg;
  colors.spotlight = "transparent";
  colors.glow = "transparent";
  return { ...theme, colors };
}
