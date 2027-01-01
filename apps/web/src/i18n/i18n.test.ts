import { readFileSync } from "node:fs";
import { readdir, readFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { createI18n, resources } from ".";
import { parseCopy } from "./copy";

const src = resolve(import.meta.dirname, "..");
const repo = resolve(src, "../../..");

/** What every source file but the tests says, read side by side since each can be slow to open. */
async function sources(dir: string): Promise<string[]> {
  const files = (await readdir(dir, { recursive: true })).filter(
    (name) => /\.tsx?$/.test(name) && !/\.test\.tsx?$/.test(name),
  );
  return Promise.all(files.map((name) => readFile(join(dir, name), "utf8")));
}

function keys(obj: object, prefix = ""): string[] {
  return Object.entries(obj).flatMap(([k, v]) =>
    typeof v === "object" && v !== null ? keys(v as object, `${prefix}${k}.`) : [`${prefix}${k}`],
  );
}

/** The English message a key names. */
const at = (key: string) =>
  key
    .split(".")
    .reduce<unknown>(
      (node, part) => (node as Record<string, unknown>)[part],
      resources.en.translation,
    );

describe("translation", () => {
  it("writes numbers as the language does, and leaves words alone", () => {
    const people = { "spaces.people_one": "{{count}}", "spaces.people_other": "{{count}}" };
    const own = { de: people, "ar-EG": people };
    const said = (locale: string, count: number) =>
      createI18n("Lantern Club", locale, own).t("spaces.people", { count });
    expect(said("en", 1250)).toBe("1,250 people");
    expect(said("de", 1250)).toBe("1.250");
    expect(said("ar-EG", 12)).toBe("١٢");
    const page = createI18n("Lantern Club", "de").t("app.pageTitle", { page: "2026" });
    expect(page).toBe("2026 · Lantern Club");
  });

  it("puts the instance name in as a variable", () => {
    const i18n = createI18n("Lantern Club", "en");
    expect(i18n.t("home.lead")).toMatch(/^Lantern Club is where friends/);
    expect(i18n.t("app.pageTitle", { page: "Settings" })).toBe("Settings · Lantern Club");
  });

  it("says what the instance calls the Narrator, and the welcome it wrote", () => {
    const own = parseCopy(readFileSync(resolve(repo, "deploy/copy.example.ftl"), "utf8"));
    if (!own.ok) throw new Error(own.errors.join());
    for (const locale of ["en", "en-GB"]) {
      const i18n = createI18n("Lantern Club", locale, { en: own.messages });
      expect(i18n.t("home.heading")).toBe("Come in out of the rain");
      expect(i18n.t("home.lead")).toBe(
        "Lantern Club plays social deduction games around a real table and online. Your Game Master will show you how.",
      );
      expect(i18n.t("room.lobby.waiting", { narrator: "Ana" })).toMatch(/^Ana is the Game Master,/);
      expect(i18n.t("board.narrators.title")).toBe("Two Game Masters");
      expect(i18n.t("nav.home")).toBe("Home");
      expect(i18n.t("nav.spaces")).toBe("Clubs");
      expect(i18n.t("spaces.space")).toBe("Club");
      expect(i18n.t("spaces.groups.none")).toMatch(/^No tables yet/);
      expect(i18n.t("spaces.leave.go", { place: i18n.t("words.group") })).toBe("Leave the table");
    }
    // Nobody else's words change.
    expect(createI18n("Lantern Club", "en").t("home.heading")).toBe("Pull up a chair");
  });

  it("calls the Narrator only what the instance does", () => {
    const messages = keys(resources.en.translation).filter((key) => !key.startsWith("words."));
    expect(messages.filter((key) => String(at(key)).includes("Narrator"))).toEqual([]);
  });

  it("calls spaces and groups only what the instance does", () => {
    const messages = keys(resources.en.translation).filter((key) => !key.startsWith("words."));
    // Without what it puts in, whose names have the words in them, and another kind of group.
    const said = (key: string) => String(at(key)).replace(/{{\w+}}|age group/g, "");
    expect(messages.filter((key) => /\b(space|group)s?\b/i.test(said(key)))).toEqual([]);
    // They could start with any letter, so they can't follow "a".
    const word = /\ban? {{(space|group)s?Word}}/i;
    expect(messages.filter((key) => word.test(String(at(key))))).toEqual([]);
  });

  it("falls back to English for a locale it doesn't have", () => {
    const i18n = createI18n("Lantern Club", "xx");
    expect(i18n.t("nav.home")).toBe("Home");
  });

  it("has every static key the code asks for", async () => {
    // `count_one` and `count_other` are the plurals of `count`.
    const known = new Set(
      keys(resources.en.translation).flatMap((key) => [key, key.replace(/_(one|other)$/, "")]),
    );
    const used = (await sources(src)).flatMap((source) =>
      [...source.matchAll(/\bt\(\s*"([\w.-]+)"/g)].map((m) => m[1] ?? ""),
    );
    expect(used.length).toBeGreaterThan(20);
    expect(used.filter((key) => !known.has(key))).toEqual([]);
  });

  it("keeps the instance name out of the messages, except the attribution", () => {
    const leaks = keys(resources.en.translation).filter(
      (key) => String(at(key)).includes("Hushfire") && key !== "footer.poweredBy",
    );
    expect(leaks).toEqual([]);
  });
});
