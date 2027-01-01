import { describe, expect, it } from "vitest";
import { designed, loadSettings, resolveSettings, saveSettings, type Settings } from "./settings";

describe("display settings", () => {
  it("follow the system until overridden", () => {
    expect(
      resolveSettings(designed, { dark: false, reducedMotion: true, moreContrast: true }),
    ).toEqual({
      theme: "day",
      contrast: "high",
      motion: "calm",
      font: "brand",
      spacing: "normal",
    });
    expect(
      resolveSettings(designed, { dark: true, reducedMotion: false, moreContrast: false }),
    ).toMatchObject({
      theme: "night",
      contrast: "normal",
      motion: "full",
    });
  });

  it("let the player override the system", () => {
    expect(
      resolveSettings(
        {
          theme: "night",
          contrast: "normal",
          motion: "off",
          font: "readable",
          spacing: "wide",
          story: "brief",
          votes: "key",
          time: "never",
          asks: "alone",
          dim: "on",
          warns: "both",
          buzz: "on",
          streaming: "off",
        },
        { dark: false, reducedMotion: false, moreContrast: true },
      ),
    ).toEqual({
      theme: "night",
      contrast: "normal",
      motion: "off",
      font: "readable",
      spacing: "wide",
    });
  });

  it("survive a reload, and ignore values they don't know", () => {
    const chosen: Settings = {
      theme: "day",
      contrast: "high",
      motion: "off",
      font: "readable",
      spacing: "wide",
      story: "brief",
      votes: "every",
      time: "often",
      asks: "table",
      dim: "off",
      buzz: "off",
      streaming: "on",
      warns: "buzz",
    };
    saveSettings(chosen);
    expect(loadSettings(designed)).toEqual(chosen);
    localStorage.setItem("hushfire.settings.v1", '{"theme":"neon","motion":"calm"}');
    expect(loadSettings(designed)).toEqual({ ...designed, motion: "calm" });
    localStorage.setItem("hushfire.settings.v1", "not json");
    expect(loadSettings(designed)).toEqual(designed);
  });
});
