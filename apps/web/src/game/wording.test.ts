import type { Line, Text, Told, View } from "@hushfire/engine";
import { builtInGames, defaultGame } from "@hushfire/engine/games";
import { moments, narratorStory, publicStory } from "@hushfire/engine/samples";
import { describe, expect, it } from "vitest";
import { packs, standard } from "./texts";
import { createWording, gameTitle, offeredGames } from "./wording";

/** Every pack's manifest, by path. */
const manifests = import.meta.glob<string>("../../../../content/*/*/pack.yaml", {
  query: "?raw",
  import: "default",
  eager: true,
});

const names = ["Ana", "Cai", "Dee", "Eli", "Fay"];
const wording = createWording((seat) => names[seat] ?? "");

/** Every message in a view. */
function texts(value: unknown): Text[] {
  if (Array.isArray(value)) return value.flatMap(texts);
  if (typeof value !== "object" || value === null) return [];
  const own = "key" in value && "details" in value ? [value as Text] : [];
  return [...own, ...Object.values(value).flatMap(texts)];
}

describe("the game's words", () => {
  it("has a sentence for every message in a whole game", () => {
    const views: View[] = Object.values(moments).flatMap((m) => [m.narrator, ...m.seats]);
    const lines: Line[] = [...narratorStory, ...publicStory];
    const said = texts([views, lines]);
    expect(said.length).toBeGreaterThan(50);
    const missing = said.filter((text) => wording.say(text) === text.key.replaceAll("-", " "));
    expect(missing).toEqual([]);
    for (const text of said) expect(wording.say(text)).not.toMatch(/[{}$]|undefined/);
  });

  it("words names, seats, yes or no, and lists", () => {
    const say = (key: string, details: Text["details"]) => wording.say({ key, details });
    const seat = { seat: 1 };
    expect(say("announced-role", { seat, role: { name: "seer" } })).toBe("Cai was the Seer.");
    expect(say("announced-alive", { seat, alive: { "yes-no": false } })).toBe("Cai is dead.");
    const together = { list: [{ seat: 0 }, { seat: 1 }, { seat: 2 }] };
    expect(say("woken-together", { with: together })).toContain("Ana, Cai, and Dee");
    expect(say("votes-left", { votes: { number: 1 } })).toBe("1 vote left");
  });

  it("words what someone wrote while it's kept, and says so once it isn't", () => {
    const kept: Partial<Record<string, string>> = { "12": "Dee hesitated" };
    const noting = createWording(
      (seat) => names[seat] ?? "",
      defaultGame,
      "en",
      (id) => kept[id],
    );
    const note = (id: string) =>
      noting.say({ key: "noted", details: { words: { "free-text": id } } });
    expect(note("12")).toBe("Note: Dee hesitated");
    expect(note("13")).toBe("Note: (no longer kept)");
    expect(wording.say({ key: "noted", details: { words: { "free-text": "12" } } })).toBe(
      "Note: (no longer kept)",
    );
  });

  it("uses the fallback, then the key, when there's no sentence", () => {
    const details = {};
    const fallback = "game-ended";
    expect(wording.say({ key: "no-such", fallback, details })).toBe("The game is over.");
    expect(wording.say({ key: "no-such", details })).toBe("no such");
  });

  it("words what a seat was told from that seat's side", () => {
    const told = { about: { seat: 0 }, fact: "role", value: { name: "werewolf" } };
    expect(wording.told(0, told)).toBe("You are the Werewolf.");
    expect(wording.told(1, told)).toBe("You learned that Ana is the Werewolf.");
    expect(wording.help("role", "werewolf")).toMatch(/^Each night/);
  });

  it("words what the Narrator gives a player at the table, the pack's way first", () => {
    const team = (name: string) => ({ about: { seat: 0 }, fact: "team", value: { name } });
    expect(wording.gesture(1, team("werewolves"))).toBe("Nod: yes, a werewolf");
    expect(wording.gesture(1, team("village"))).toBe("Shake your head: the village");

    // Without the pack's own, the standard library's.
    const role = { about: { seat: 0 }, fact: "role", value: { name: "werewolf" } };
    expect(wording.gesture(1, role)).toBe("Point to Ana, then show the card: Werewolf.");
    expect(wording.gesture(0, role)).toBe("Show them their card: Werewolf.");
    const other = { about: "game" as const, fact: "weather", value: { number: 3 } };
    expect(wording.gesture(0, other)).toBe("Show them the card.");
  });
});

describe("the games", () => {
  it("are those of the packs built in, the default among them, each with a name", () => {
    const ids = builtInGames.map(({ id }) => id);
    expect(ids).toContain(defaultGame);
    expect(offeredGames(ids)).toEqual(ids);
    const titles = ids.map((id) => gameTitle(id));
    expect(titles.filter((title) => ids.includes(title))).toEqual([]);
    expect(new Set(titles).size).toBe(ids.length);
  });

  it("fall back on English, which every pack and the standard library is complete in", () => {
    // Games may share a pack, as Fenlight's two scripts do, and then share its text.
    const texts = new Set(Object.values(packs).map(({ text }) => text));
    expect(Object.keys(manifests).length).toBeGreaterThanOrEqual(texts.size);
    for (const manifest of Object.values(manifests))
      expect(manifest).toMatch(/^base-language: en$/m);
    for (const { text } of Object.values(packs)) expect(text.en).toContain("pack-name =");
    expect(standard.en).toContain("announced-role =");
  });

  it("are offered as the instance enables them, or else the default", () => {
    expect(offeredGames([])).toEqual(["werewolf"]);
    expect(offeredGames(["low-tide"])).toEqual(["low-tide"]);
    expect(offeredGames(["low-tide", "nonesuch", "werewolf", "low-tide"])).toEqual([
      "low-tide",
      "werewolf",
    ]);
    expect(offeredGames(["nonesuch"])).toEqual(["werewolf"]);
  });

  it("word what Low Tide's roles learn, and how the Narrator shows it at a table", () => {
    const tide = createWording((seat) => names[seat] ?? "", "low-tide");
    const told = (fact: string, value: Told["value"], about: Told["about"] = "game"): Told => ({
      about,
      fact,
      value,
    });
    const might = told("might-be", { name: "netmender" }, { seat: 1 });
    expect(tide.told(0, might)).toBe("You learned that Cai might be the Netmender.");
    expect(tide.gesture(0, might)).toBe("Point to Cai, then show the card: Netmender.");
    const none = told("none-in-play", { name: "wanderer" });
    expect(tide.told(0, none)).toBe(
      "You learned that nobody holds a role of this kind: Wanderers.",
    );
    expect(tide.told(0, told("wisp-among", { "yes-no": true }))).toMatch(/is one of the two/);
    expect(tide.gesture(0, told("wisp-among", { "yes-no": false }))).toMatch(/^Shake your head/);
    expect(tide.told(0, told("mire-pairs", { number: 0 }))).toMatch(/no two neighbours/);
    expect(tide.told(0, told("mire-pairs", { number: 1 }))).toMatch(/one pair of neighbours/);
    expect(tide.told(0, told("mire-pairs", { number: 2 }))).toMatch(/2 pairs of neighbours/);
    expect(tide.told(0, told("mire-neighbours", { number: 2 }))).toMatch(/both of your/);
    const row = (seat: number, role: string, team: string) => ({
      map: {
        seat: { seat },
        role: { name: role },
        team: { name: team },
        alive: { "yes-no": true },
      },
    });
    const roster = { list: [row(0, "netmender", "lantern"), row(1, "corpse-candle", "mire")] };
    expect(tide.told(0, told("every-role", roster))).toBe(
      "You saw every player's true role: Ana (Netmender, The lantern) and Cai (Corpse-candle, The mire).",
    );
  });

  it("word a role named under another fact as the role, as the bluffs are", () => {
    const bluffs: Told = {
      about: "game",
      fact: "bluffs",
      value: { list: [{ name: "seer" }, { name: "hunter" }] },
    };
    expect(wording.told(0, bluffs)).toBe(
      "Roles not in play, which you could claim: Seer and Hunter.",
    );
    expect(wording.name("phase", "night")).toBe("Night");
    expect(wording.name("whatever", "werewolves")).toBe("The werewolves");
  });

  it("are named and worded from their own packs", () => {
    expect(gameTitle("werewolf")).toBe("Folk Werewolf");
    expect(gameTitle("low-tide")).toBe("Low Tide");
    const tide = createWording((seat) => names[seat] ?? "", "low-tide");
    expect(tide.name("role", "corpse-candle")).toBe("Corpse-candle");
    expect(tide.name("role", "seer")).toBe("seer");
    expect(wording.name("role", "seer")).toBe("Seer");
  });
});
