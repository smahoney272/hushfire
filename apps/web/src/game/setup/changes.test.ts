import type { Dealing } from "@hushfire/engine/board";
import { expect, it } from "vitest";
import { countsFor, isChanged, setCopies, setCount, setPlayers, setRole } from "./changes";

const dealing: Dealing = {
  roles: [
    { role: "villager", category: "village", copies: 4 },
    { role: "werewolf", category: "werewolves", copies: 2 },
  ],
  counts: {
    "10": { village: 8, werewolves: 2 },
    "5": { village: 4, werewolves: 1 },
    "6": { village: 5, werewolves: 1 },
  },
};

it("is the pack's own setup again once everything is put back", () => {
  let changes = setRole({}, "werewolf", false);
  changes = setCopies(changes, dealing, "villager", 6);
  changes = setCount(changes, dealing, 6, "village", 4);
  changes = setPlayers(changes, dealing, 6, 10);
  expect(changes).toEqual({
    without: ["werewolf"],
    copies: { villager: 6 },
    counts: { "6": { village: 4, werewolves: 1 } },
    players: { min: 6, max: 10 },
  });
  changes = setRole(changes, "werewolf", true);
  changes = setCopies(changes, dealing, "villager", 4);
  changes = setCount(changes, dealing, 6, "village", 5);
  changes = setPlayers(changes, dealing, 5, 10);
  expect(changes).toEqual({});
  expect(isChanged(changes)).toBe(false);
});

it("drops what's said about a role or a table that's gone", () => {
  const twice = setCopies({}, dealing, "villager", 6);
  expect(setRole(twice, "villager", false)).toEqual({ without: ["villager"] });
  const five = setCount({}, dealing, 5, "village", 3);
  expect(countsFor(five, dealing, 5)).toEqual({ village: 3, werewolves: 1 });
  expect(setPlayers(five, dealing, 6, 10)).toEqual({ players: { min: 6, max: 10 } });
});
