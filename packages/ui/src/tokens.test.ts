import { readFileSync } from "node:fs";
import { resolve as resolvePath } from "node:path";
import { describe, expect, it } from "vitest";
import {
  applyOverrides,
  colorTokenNames,
  hearthlight,
  shadowTokenNames,
  themeCss,
  themeIds,
} from "./tokens";

interface BrandToken {
  name: string;
  value: Record<string, string>;
}
interface BrandPack {
  color: { tokens: BrandToken[] };
  shadow: { tokens: BrandToken[] };
}

const brandPack = JSON.parse(
  readFileSync(
    resolvePath(import.meta.dirname, "../../../docs/design/mockups/brand/tokens.json"),
    "utf8",
  ),
) as BrandPack;

/** Resolves `{alias}` references the way the brand pack writes them. */
function resolve(tokens: BrandToken[], theme: string, value: string): string {
  const alias = /^\{(.+)\}$/.exec(value)?.[1];
  if (!alias) return value;
  const target = tokens.find((t) => t.name === alias);
  if (!target) throw new Error(`unknown alias ${alias}`);
  return resolve(tokens, theme, target.value[theme] ?? "");
}

describe("Hearthlight tokens", () => {
  it("match the brand pack, colour for colour", () => {
    const tokens = brandPack.color.tokens;
    expect(tokens.map((t) => t.name)).toEqual([...colorTokenNames]);
    for (const id of themeIds) {
      for (const token of tokens) {
        expect(hearthlight[id].colors[token.name as never], `${id} ${token.name}`).toBe(
          resolve(tokens, id, token.value[id] ?? ""),
        );
      }
    }
  });

  it("match the brand pack's shadows", () => {
    expect(brandPack.shadow.tokens.map((t) => t.name)).toEqual([...shadowTokenNames]);
    for (const id of themeIds) {
      for (const token of brandPack.shadow.tokens) {
        expect(hearthlight[id].shadows[token.name as never]).toBe(token.value[id]);
      }
    }
  });

  it("render one CSS rule per theme with every token", () => {
    const css = themeCss(hearthlight, hearthlight);
    expect(css).toContain(':root[data-theme="night"]');
    expect(css).toContain(':root[data-theme="day"]');
    expect(css).toContain("--surface-raised: #2C2540;");
    expect(css).toContain("color-scheme: light;");
    expect(css).toContain(':root[data-theme="day"][data-contrast="high"]');
    expect(css.match(/--focus:/g)).toHaveLength(4);
  });

  it("keep aliases in step when an instance overrides the accent", () => {
    const theme = applyOverrides(hearthlight.night, { ember: "#7FD1AE", smoke: "#C3B8FF" });
    expect(theme.colors.ember).toBe("#7FD1AE");
    expect(theme.colors.focus).toBe("#7FD1AE");
    expect(theme.colors["faction-wild"]).toBe("#C3B8FF");
    expect(theme.colors["faction-town"]).toBe(hearthlight.night.colors["faction-town"]);
  });
});
