/**
 * Hearthlight design tokens: the default Hushfire theme.
 *
 * These mirror `docs/design/mockups/brand/tokens.json`. A test keeps the two in step, so change
 * the brand pack and this file together.
 */

/** The two themes every instance ships. Day and night are literally the two themes. */
export const themeIds = ["night", "day"] as const;
/** A theme id. */
export type ThemeId = (typeof themeIds)[number];

/** Every colour token, in brand-pack order. */
export const colorTokenNames = [
  "bg",
  "surface",
  "surface-raised",
  "line",
  "line-strong",
  "text",
  "text-muted",
  "ember",
  "ember-fill",
  "on-ember",
  "ember-mark",
  "smoke",
  "lantern",
  "spotlight",
  "glow",
  "silhouette",
  "curtain",
  "faction-town",
  "faction-shadow",
  "faction-wild",
  "danger",
  "focus",
] as const;
/** A colour token name. */
export type ColorToken = (typeof colorTokenNames)[number];
/** One theme's colours. */
export type ThemeColors = Record<ColorToken, string>;

/** Shadow tokens, which differ between themes. */
export const shadowTokenNames = ["shadow-paper", "shadow-glow", "shadow-lift"] as const;
/** A shadow token name. */
export type ShadowToken = (typeof shadowTokenNames)[number];

/** A complete theme: colours and shadows. */
export interface Theme {
  colors: ThemeColors;
  shadows: Record<ShadowToken, string>;
  /** The CSS `color-scheme` that matches the theme. */
  scheme: "dark" | "light";
}

const night: Theme = {
  scheme: "dark",
  colors: {
    bg: "#14121F",
    surface: "#211C30",
    "surface-raised": "#2C2540",
    line: "#3A3350",
    "line-strong": "#6A6082",
    text: "#F3E9DA",
    "text-muted": "#B8AC9C",
    ember: "#FF9A57",
    "ember-fill": "#FF9A57",
    "on-ember": "#14121F",
    "ember-mark": "#FF9A57",
    smoke: "#A99BFF",
    lantern: "#FFB547",
    spotlight: "rgba(255, 181, 71, 0.20)",
    glow: "rgba(255, 154, 87, 0.22)",
    silhouette: "#07060D",
    curtain: "#7A2A1C",
    "faction-town": "#8FD3F5",
    "faction-shadow": "#F26262",
    "faction-wild": "#A99BFF",
    danger: "#F26262",
    focus: "#FF9A57",
  },
  shadows: {
    "shadow-paper": "0 6px 0 rgba(0, 0, 0, 0.45)",
    "shadow-glow": "0 0 0 8px rgba(255, 154, 87, 0.22), 0 0 40px rgba(255, 154, 87, 0.22)",
    "shadow-lift": "0 24px 60px -20px rgba(255, 154, 87, 0.22)",
  },
};

const day: Theme = {
  scheme: "light",
  colors: {
    bg: "#F6EFE3",
    surface: "#FFF9F0",
    "surface-raised": "#EFE4D2",
    line: "#D9CBB6",
    "line-strong": "#8C7A66",
    text: "#2A1F1A",
    "text-muted": "#6B5648",
    ember: "#A63A0B",
    "ember-fill": "#E8692C",
    "on-ember": "#2A1F1A",
    "ember-mark": "#C94F17",
    smoke: "#4B3F8C",
    lantern: "#8A5700",
    spotlight: "rgba(255, 226, 170, 0.75)",
    glow: "rgba(232, 105, 44, 0.16)",
    silhouette: "#2A1F1A",
    curtain: "#B33520",
    "faction-town": "#1F6AA5",
    "faction-shadow": "#8E1B14",
    "faction-wild": "#4B3F8C",
    danger: "#B8231A",
    focus: "#A63A0B",
  },
  shadows: {
    "shadow-paper": "0 6px 0 rgba(42, 31, 26, 0.18)",
    "shadow-glow": "0 0 0 8px rgba(232, 105, 44, 0.16), 0 0 40px rgba(232, 105, 44, 0.16)",
    "shadow-lift": "0 24px 60px -20px rgba(232, 105, 44, 0.18)",
  },
};

/** The Hearthlight themes, before any instance overrides. */
export const hearthlight: Readonly<Record<ThemeId, Theme>> = { night, day };

/**
 * The colour tokens an instance operator may change (brand book, "Whitelabelling"). Everything
 * else, including the faction colours, is the same on every instance.
 */
export const overridableTokens = [
  "ember",
  "ember-fill",
  "on-ember",
  "ember-mark",
  "smoke",
] as const;
/** A colour token an instance may override. */
export type OverridableToken = (typeof overridableTokens)[number];
/** An instance's colour overrides for one theme. */
export type ThemeOverrides = Partial<Record<OverridableToken, string>>;

/**
 * Applies an instance's overrides to a theme. Tokens defined as aliases follow their source:
 * `focus` follows `ember`, and `faction-wild` follows `smoke`.
 */
export function applyOverrides(theme: Theme, overrides: ThemeOverrides = {}): Theme {
  const colors: ThemeColors = { ...theme.colors };
  for (const name of overridableTokens) {
    const value = overrides[name];
    if (value !== undefined) colors[name] = value;
  }
  colors.focus = colors.ember;
  colors["faction-wild"] = colors.smoke;
  return { ...theme, colors };
}

/**
 * Renders themes as CSS custom properties: a rule for each `data-theme` value, and one for the same theme in high
 * contrast, with `data-contrast="high"`.
 */
export function themeCss(
  themes: Readonly<Record<ThemeId, Theme>>,
  high: Readonly<Record<ThemeId, Theme>>,
): string {
  return themeIds
    .flatMap((id) => [
      { on: `[data-theme="${id}"]`, theme: themes[id] },
      { on: `[data-theme="${id}"][data-contrast="high"]`, theme: high[id] },
    ])
    .map(({ on, theme }) => {
      const props = [
        ...colorTokenNames.map((name) => `--${name}: ${theme.colors[name]};`),
        ...shadowTokenNames.map((name) => `--${name}: ${theme.shadows[name]};`),
        `color-scheme: ${theme.scheme};`,
      ];
      return `:root${on} {\n  ${props.join("\n  ")}\n}`;
    })
    .join("\n");
}
