import { expect, it } from "vitest";
import { anything, asks, found, type Finding } from "./finding";
import { factsOf, registerWords } from "../game/library";
import type { PublishedSetup } from "./generated/protocol";

const setup = (name: string, more: Partial<PublishedSetup> = {}): PublishedSetup => ({
  id: name,
  setup: { name, game: "werewolf", modifiers: [], changes: {} },
  players: { least: 5, most: 10 },
  roles: 6,
  complex: 0,
  mine: false,
  hidden: false,
  at: 0,
  key: name,
  plays: 0,
  likes: 0,
  played: false,
  liked: false,
  ...more,
});
const all = [
  setup("Quick one", { at: 3, complex: 1, plays: 9 }),
  setup("Big night", { at: 1, plays: 2, likes: 2, players: { least: 10, most: 18 } }),
  setup("Émile's", { at: 2, complex: 4 }),
];
const names = (finding: Partial<Finding>) =>
  found(all, { ...anything, ...finding }, (one) => one.setup.name, "en").map(
    (one) => one.setup.name,
  );

it("puts them in order", () => {
  expect(names({})).toEqual(["Quick one", "Émile's", "Big night"]);
  expect(names({ order: "played" })).toEqual(["Quick one", "Big night", "Émile's"]);
  expect(names({ order: "liked" })).toEqual(["Big night", "Quick one", "Émile's"]);
  expect(names({ order: "name" })).toEqual(["Big night", "Émile's", "Quick one"]);
  expect(names({ order: "simplest" })).toEqual(["Big night", "Quick one", "Émile's"]);
});

it("finds by name, players and game", () => {
  expect(names({ words: " NIGHT " })).toEqual(["Big night"]);
  expect(names({ players: "10" })).toHaveLength(3);
  expect(names({ players: "11" })).toEqual(["Big night"]);
  expect(names({ game: "low-tide" })).toEqual([]);
});

it("finds those that suit someone's age", () => {
  const facts = factsOf("werewolf");
  if (!facts) throw new Error("the app comes with Werewolf");
  const older = { ...facts, id: "for-teens", rating: "teen" as const };
  registerWords("teens", { games: [older], text: {} });
  const some = [
    ...all,
    setup("Grim", {
      setup: { name: "Grim", game: "for-teens", modifiers: [], changes: {} },
    }),
  ];
  const suiting = (suits: Finding["suits"]) =>
    found(some, { ...anything, suits }, (one) => one.setup.name, "en");
  expect(suiting("everyone")).toHaveLength(3);
  expect(suiting("teen")).toHaveLength(4);
  expect(suiting("adult")).toHaveLength(4);
});

it("says how much the roles ask", () => {
  expect(asks({ roles: 6, complex: 0 })).toBe("little");
  expect(asks({ roles: 6, complex: 2 })).toBe("some");
  expect(asks({ roles: 6, complex: 3 })).toBe("much");
});
