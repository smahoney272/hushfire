import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { GameChoice } from "./GameChoice";
import { createWording, gameTitle } from "./wording";

vi.mock("./texts", async (importOriginal) => {
  const { withFrench } = await import("../test/language");
  return withFrench(await importOriginal());
});

const names = ["Ana", "Cai", "Dee"];
const seatName = (seat: number) => names[seat] ?? "";
const together = { list: [{ seat: 0 }, { seat: 1 }, { seat: 2 }] };

describe("the game's words in the instance's language", () => {
  it("come from the pack's and the standard library's translations", () => {
    const french = createWording(seatName, "werewolf", "fr");
    expect(
      french.say({ key: "announced-role", details: { seat: { seat: 1 }, role: { name: "seer" } } }),
    ).toBe("Cai avait le rôle : Voyante.");
    expect(french.name("role", "seer")).toBe("Voyante");
  });

  it("count and join lists as the language does", () => {
    const french = createWording(seatName, "werewolf", "fr");
    // In French, nought takes the singular.
    expect(french.say({ key: "votes-left", details: { votes: { number: 0 } } })).toBe(
      "0 vote restant",
    );
    expect(french.say({ key: "woken-together", details: { with: together } })).toBe(
      "Tu te réveilles avec ton groupe : Ana, Cai et Dee.",
    );
    expect(french.list(names)).toBe("Ana, Cai et Dee");
  });

  it("fall back to English for anything not translated, worded as English", () => {
    const french = createWording(seatName, "werewolf", "fr");
    expect(french.name("role", "hunter")).toBe("Hunter");
    expect(
      french.say({
        key: "announced-alive",
        details: { seat: { seat: 1 }, alive: { "yes-no": false } },
      }),
    ).toBe("Cai is dead.");
    // A game without French uses the standard library's French, and its own English names.
    const tide = createWording(seatName, "low-tide", "fr");
    expect(tide.name("role", "corpse-candle")).toBe("Corpse-candle");
    expect(
      tide.say({
        key: "announced-role",
        details: { seat: { seat: 1 }, role: { name: "corpse-candle" } },
      }),
    ).toBe("Cai avait le rôle : Corpse-candle.");
  });

  it("use the language's translation for a regional language", () => {
    expect(createWording(seatName, "werewolf", "fr-CA").name("role", "seer")).toBe("Voyante");
    expect(gameTitle("werewolf", "fr-CA")).toBe("Loup-garou du village");
  });

  it("are English for a language with no translation", () => {
    const german = createWording(seatName, "werewolf", "de");
    expect(german.say({ key: "woken-together", details: { with: together } })).toBe(
      "You wake with your group: Ana, Cai, and Dee.",
    );
    expect(gameTitle("werewolf", "de")).toBe("Folk Werewolf");
  });

  it("name the games on offer, accessibly", async () => {
    const { container } = renderInApp(
      <GameChoice games={["werewolf", "low-tide"]} game="werewolf" onChange={() => {}} />,
      "fr",
    );
    expect(screen.getByRole("option", { name: "Loup-garou du village" })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "Low Tide" })).toBeInTheDocument();
    expect(await axeViolations(container)).toEqual([]);
  });
});
