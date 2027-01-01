import { describe, expect, it } from "vitest";
import {
  checkContrast,
  contrastRatio,
  highContrast,
  luminance,
  parseHex,
  suggestShade,
  toHex,
} from "./contrast";
import { applyOverrides, hearthlight, themeIds } from "./tokens";

const hex = (value: string) => {
  const rgb = parseHex(value);
  if (!rgb) throw new Error(value);
  return rgb;
};

describe("contrast maths", () => {
  it("matches the WCAG extremes", () => {
    expect(contrastRatio(hex("#000"), hex("#FFFFFF"))).toBeCloseTo(21, 5);
    expect(contrastRatio(hex("#777777"), hex("#777777"))).toBe(1);
  });

  it("rejects colours it can't check", () => {
    expect(parseHex("rgba(0,0,0,0.2)")).toBeUndefined();
    expect(parseHex("#12345")).toBeUndefined();
  });

  it("round-trips hex", () => {
    expect(toHex(hex("#a63a0b"))).toBe("#A63A0B");
  });
});

describe.each(themeIds)("the Hearthlight %s theme", (id) => {
  const { colors } = hearthlight[id];

  it("passes every contrast rule", () => {
    expect(checkContrast(colors)).toEqual([]);
  });

  it("keeps town lighter than shadow, so factions differ in more than hue", () => {
    expect(luminance(hex(colors["faction-town"]))).toBeGreaterThan(
      luminance(hex(colors["faction-shadow"])),
    );
  });
});

describe.each(themeIds)("the %s theme in high contrast", (id) => {
  const instances = [
    hearthlight[id],
    // An instance's own accent, which only just passes.
    applyOverrides(hearthlight[id], id === "day" ? { ember: "#0B6E4F" } : { ember: "#7FD1AE" }),
  ];

  it.each(instances)("reads at 7:1 or more, wherever words go", (theme) => {
    const { colors } = highContrast(theme);
    expect(checkContrast(colors)).toEqual([]);
    const grounds = [colors.bg, colors.surface, colors["surface-raised"]].map(hex);
    const read = ["text", "text-muted", "ember", "smoke", "lantern", "danger"] as const;
    const factions = ["faction-town", "faction-shadow", "faction-wild"] as const;
    for (const name of [...read, ...factions])
      for (const ground of grounds)
        expect(contrastRatio(hex(colors[name]), ground), name).toBeGreaterThanOrEqual(7);
    expect(
      contrastRatio(hex(colors["on-ember"]), hex(colors["ember-fill"])),
    ).toBeGreaterThanOrEqual(7);
    for (const ground of grounds)
      expect(contrastRatio(hex(colors["line-strong"]), ground)).toBeGreaterThanOrEqual(4.5);
  });

  it("keeps an instance's own hues", () => {
    const { colors } = highContrast(hearthlight[id]);
    const { r, g, b } = hex(colors.ember);
    expect(r).toBeGreaterThan(g);
    expect(g).toBeGreaterThan(b);
  });
});

describe("instance accents", () => {
  it("are rejected when they fail, with a passing shade suggested", () => {
    const theme = applyOverrides(hearthlight.day, { ember: "#F0A070" });
    const violations = checkContrast(theme.colors);
    const emberOnBg = violations.find((v) => v.fg === "ember" && v.bg === "bg");
    expect(emberOnBg).toBeDefined();
    const suggestion = hex(emberOnBg?.suggestion ?? "");
    expect(contrastRatio(suggestion, hex(theme.colors.bg))).toBeGreaterThanOrEqual(4.5);
  });

  it("suggest the nearest shade, not black or white", () => {
    const shade = suggestShade(hex("#F0A070"), hex("#F6EFE3"), 4.5);
    expect(toHex(shade)).not.toBe("#000000");
  });
});
