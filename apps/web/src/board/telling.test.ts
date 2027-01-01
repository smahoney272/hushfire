import type { NarratorSeat, Prompt, ToldTruth } from "@hushfire/engine";
import { describe, expect, it } from "vitest";
import { loadDisplay, markTold, saveDisplay, track } from "./telling";

const told = (team: string): ToldTruth => ({
  told: { about: { seat: 0 }, fact: "team", value: { name: team } },
  truth: { name: team },
  correct: true,
  chosenBy: "truth",
});

const seeRole: Prompt = {
  id: "see-role-1",
  label: "see-role",
  wording: { key: "see-role", details: {} },
  kind: "acknowledge",
  canChange: false,
  standing: "asked",
};

/** A seat that has been told these things, and is asked these prompts. */
const seat = (n: number, items: ToldTruth[], prompts: Prompt[] = []): NarratorSeat => ({
  seat: n,
  facts: [],
  appears: [],
  told: items,
  you: { seat: n, told: items.map((i) => i.told), prompts },
});

describe("what the Narrator has still to tell", () => {
  it("starts with nothing, whatever players were told before", () => {
    const first = track(undefined, [seat(0, [told("village")]), seat(1, [])]);
    expect(first.due).toEqual([]);
    expect(first.fresh).toEqual([]);
  });

  it("is due as soon as a player is told something, until it's done", () => {
    const first = track(undefined, [seat(0, []), seat(1, [told("village")])]);
    const next = track(first, [seat(0, []), seat(1, [told("village"), told("werewolves")])]);
    expect(next.due).toEqual([{ seat: 1, item: 1 }]);
    expect(next.fresh).toEqual([{ seat: 1, item: 1 }]);
    // Nothing new: the same, so the board doesn't redraw or announce it again.
    expect(track(next, [seat(0, []), seat(1, [told("village"), told("werewolves")])])).toBe(next);
  });

  it("leaves out what players read for themselves from the roles card", () => {
    const first = track(undefined, [seat(0, [])]);
    const next = track(first, [seat(0, [told("village")], [seeRole])]);
    expect(next.due).toEqual([]);
    // Once they've seen it, what comes after is due again.
    const later = track(next, [seat(0, [told("village"), told("werewolves")])]);
    expect(later.due).toEqual([{ seat: 0, item: 1 }]);
  });

  it("forgets what going back takes away", () => {
    const first = track(undefined, [seat(0, [])]);
    const next = track(first, [seat(0, [told("village"), told("werewolves")])]);
    expect(next.due).toHaveLength(2);
    const back = track(next, [seat(0, [told("village")])]);
    expect(back.due).toEqual([{ seat: 0, item: 0 }]);
  });
});

describe("the board's display settings", () => {
  it("show what to tell and hint, unless the Narrator turned it off on this device", () => {
    expect(loadDisplay(localStorage)).toEqual({ tell: true, hints: true, calls: false });
    saveDisplay({ tell: false, hints: false, calls: true }, localStorage);
    expect(loadDisplay(localStorage)).toEqual({ tell: false, hints: false, calls: true });
    localStorage.setItem("hushfire.board.v1", "damaged");
    expect(loadDisplay(localStorage)).toEqual({ tell: true, hints: true, calls: false });
  });

  it("takes off only what was told", () => {
    const first = track(undefined, [seat(0, [])]);
    const next = track(first, [seat(0, [told("village"), told("werewolves")])]);
    expect(markTold(next, { seat: 0, item: 0 }).due).toEqual([{ seat: 0, item: 1 }]);
  });
});
