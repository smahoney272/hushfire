import { expect, it } from "vitest";
import type { YourGame } from "../spaces/generated/protocol";
import { ranStatsOf } from "./ran";

const ran = (day: number, more: Partial<YourGame> = {}): YourGame => ({
  id: String(day),
  game: "werewolf",
  pack: null,
  modifiers: [],
  setup: null,
  players: 7,
  narrated: true,
  started_at: new Date(2026, 11, day, 20).getTime() / 1000,
  minutes: 40,
  sides: ["village"],
  drawn: false,
  ended: null,
  recap: true,
  with: [],
  ...more,
});

it("counts only what they ran, by size and by who came back", () => {
  const stats = ranStatsOf([
    ran(1, { players: 12, with: [0, 1] }),
    ran(2, { with: [0] }),
    ran(3, { with: [0, 2] }),
    ran(3, { with: [1], ended: { role: "seer", side: "village", won: true } }),
  ]);
  expect([stats.ran, stats.days]).toEqual([3, 3]);
  expect(stats.sizes).toEqual([
    { what: 7, games: 2 },
    { what: 12, games: 1 },
  ]);
  expect(stats.regulars).toEqual([{ what: 0, games: 3 }]);
});

it("keeps setups apart, and says how each came out", () => {
  const wolves = { sides: ["werewolves"] };
  const { setups } = ranStatsOf([
    ran(1),
    ran(2),
    ran(3, wolves),
    ran(4, { sides: ["village", "lovers"] }),
    ran(5, { sides: [], drawn: true }),
    ran(6, { setup: "No seer", ...wolves }),
    // Won on points, so no side won it and it isn't one that nobody won.
    ran(7, { game: "low-tide", sides: [] }),
  ]);
  expect(setups).toEqual([
    {
      game: "werewolf",
      setup: null,
      games: 5,
      decided: 5,
      outcomes: [
        { side: "village", wins: 3 },
        { side: "werewolves", wins: 1 },
        { side: "lovers", wins: 1 },
        { side: null, wins: 1 },
      ],
    },
    {
      game: "werewolf",
      setup: "No seer",
      games: 1,
      decided: 1,
      outcomes: [{ side: "werewolves", wins: 1 }],
    },
    { game: "low-tide", setup: null, games: 1, decided: 0, outcomes: [] },
  ]);
});
