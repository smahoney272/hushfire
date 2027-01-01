import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { createWording } from "../game/wording";
import { createI18n } from ".";
import { directionOf, placed } from "./direction";

const src = resolve(import.meta.dirname, "..");
const kept = (words: string) => `\u2068${words}\u2069`;

describe("languages written right to left", () => {
  it("knows which they are", () => {
    for (const language of ["ar", "ar-EG", "he", "fa", "ur", "yi", "az-Arab"])
      expect(directionOf(language), language).toBe("rtl");
    for (const language of ["en", "pt-BR", "ja", "az", "not a language", ""])
      expect(directionOf(language), language).toBe("ltr");
  });

  it("keeps words written the other way apart, and leaves the rest alone", () => {
    expect(placed("Ana", "en")).toBe("Ana");
    expect(placed("נועה", "en")).toBe(kept("נועה"));
    expect(placed("Ana", "he")).toBe(kept("Ana"));
    expect(placed("נועה", "he")).toBe("נועה");
    expect(placed("12", "he")).toBe("12");
  });

  it("does so in the app's messages and in a game's", () => {
    const page = (locale: string, name: string) =>
      createI18n("Lantern", locale).t("app.pageTitle", { page: name });
    expect(page("en", "נועה")).toBe(`${kept("נועה")} · Lantern`);
    expect(page("he", "Ana")).toBe(`${kept("Ana")} · ${kept("Lantern")}`);
    const wording = createWording(() => "נועה");
    const told = wording.told(1, { about: { seat: 0 }, fact: "role", value: { name: "seer" } });
    expect(told).toContain(kept("נועה"));
  });

  it("has no styles for one side, unless they say they're part of a drawing", () => {
    const sided =
      /^\s*((margin|padding|border)-(left|right)|left|right|border-(top|bottom)-(left|right)-radius)\s*:|(text-align|float)\s*:\s*(left|right)/;
    const folders = [src, resolve(src, "../../../packages/ui/src")];
    const found = folders.flatMap((folder) =>
      readdirSync(folder, { recursive: true, encoding: "utf8" })
        .filter((name) => name.endsWith(".css"))
        .flatMap((name) =>
          readFileSync(resolve(folder, name), "utf8")
            .split("\n")
            .filter((line) => sided.test(line) && !line.includes("either way"))
            .map((line) => `${name}: ${line.trim()}`),
        ),
    );
    expect(found).toEqual([]);
  });
});
