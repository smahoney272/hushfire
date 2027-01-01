import type { Line, Pick, SeatId, Vote } from "@hushfire/engine";
import { describe, expect, it } from "vitest";
import { follow, isRead, type Followed } from "./voteAloud";

const start: Followed = { counted: 0, turn: false };
/** A vote with these ballots in, from seat 0 on. `undefined` is one the table can't see. */
const voteOf = (picks: (Pick | undefined)[], change: Partial<Vote> = {}): Vote => {
  const totals = new Map<string, { pick: Pick; votes: number }>();
  for (const pick of picks) {
    if (pick === undefined) continue;
    const total = totals.get(JSON.stringify(pick)) ?? { pick, votes: 0 };
    totals.set(JSON.stringify(pick), { pick, votes: total.votes + 1 });
  }
  return {
    nominee: 2,
    voters: Array.from({ length: 12 }, (_, seat) => seat),
    ballots: picks.map((pick, seat) => ({ seat, ...(pick !== undefined && { pick }) })),
    totals: [...totals.values()],
    rule: "more-than-half",
    needed: 7,
    open: true,
    ...change,
  };
};
const ballot = (seat: SeatId, key = "ballot-cast"): Line => ({
  text: { key, details: { seat: { seat }, vote: { name: "yes" } } },
  to: [],
});

describe("a ballot's own line", () => {
  it("is read only when they ask for every one, or it's theirs", () => {
    for (const key of ["ballot-cast", "ballot-cast-for", "voted", "support-given"]) {
      expect(isRead(ballot(1, key), "every", 0)).toBe(true);
      for (const telling of ["count", "key"] as const) {
        expect(isRead(ballot(1, key), telling, 0)).toBe(false);
        expect(isRead(ballot(1, key), telling, undefined)).toBe(false);
        expect(isRead(ballot(0, key), telling, 0)).toBe(true);
      }
    }
    expect(isRead(ballot(1, "vote-opened-on"), "key", 0)).toBe(true);
  });
});

describe("the story in brief", () => {
  it("leaves out how the game is run, and nothing that happens in it", () => {
    const line = (key: string): Line => ({ text: { key, details: {} }, to: [] });
    for (const key of ["timing-set", "deadline-extended", "decider-random", "vote-closed"]) {
      expect(isRead(line(key), "count", 0, "brief")).toBe(false);
      expect(isRead(line(key), "count", 0, "all")).toBe(true);
    }
    const events = ["phase-began", "announced-alive", "executed", "deadline-ran-out", "game-ended"];
    for (const key of events) expect(isRead(line(key), "count", 0, "brief"), key).toBe(true);
  });
});

describe("the running count", () => {
  it("is read every few ballots, and not as the last comes in", () => {
    let now = start;
    const read = [];
    for (let cast = 0; cast <= 12; cast += 1) {
      const followed = follow(now, voteOf(Array<Pick>(cast).fill("yes")), undefined, "count");
      now = followed.now;
      read.push(...followed.news);
    }
    expect(read).toEqual([
      { cast: 3, of: 12, ahead: { yes: 3 }, needed: 7 },
      { cast: 6, of: 12, ahead: { yes: 6 }, needed: 7 },
      { cast: 9, of: 12, ahead: { yes: 9 }, needed: 7 },
    ]);
  });

  it("is less often at a big table", () => {
    const voters = Array.from({ length: 20 }, (_, seat) => seat);
    const after = (cast: number) =>
      follow(start, voteOf(Array<Pick>(cast).fill("no"), { voters }), undefined, "count").news;
    expect(after(4)).toEqual([]);
    expect(after(5)).toEqual([{ cast: 5, of: 20, ahead: { yes: 0 }, needed: 7 }]);
  });

  it("names whoever is ahead when votes are for players", () => {
    const picks: Pick[] = [{ seat: 4 }, "skip", { seat: 1 }, "skip"];
    const change = { nominee: undefined, needed: undefined } as unknown as Partial<Vote>;
    expect(follow(start, voteOf(picks, change), undefined, "count").news).toEqual([
      { cast: 4, of: 12, ahead: { seats: [4, 1], votes: 1 } },
    ]);
  });

  it("says nothing of how anyone voted when the table can't see", () => {
    const hidden = voteOf([undefined, undefined, undefined]);
    expect(follow(start, hidden, undefined, "count").news).toEqual([
      { cast: 3, of: 12, needed: 7 },
    ]);
  });

  it("starts again with the next vote, and isn't read to someone who wants only the essentials", () => {
    const three = voteOf(["yes", "yes", "yes"]);
    expect(follow(start, three, undefined, "key").news).toEqual([]);
    const { now } = follow(start, three, undefined, "count");
    const closed = follow(now, { ...three, open: false }, undefined, "count");
    expect(closed).toEqual({ now: start, news: [] });
    expect(follow(now, voteOf([]), undefined, "count").now.counted).toBe(0);
  });
});

describe("a player's own turn", () => {
  it("is always read, once", () => {
    for (const telling of ["key", "count", "every"] as const) {
      const yours = voteOf([], { turn: 0 });
      const first = follow(start, yours, 0, telling);
      expect(first.news).toEqual(["turn"]);
      expect(follow(first.now, yours, 0, telling).news).toEqual([]);
      expect(follow(start, yours, 1, telling).news).toEqual([]);
      expect(follow(start, yours, undefined, telling).news).toEqual([]);
    }
  });
});
