import { describe, expect, it } from "vitest";
import type { SideRoom, SideRooms } from "../generated/protocol";
import { newsOf } from "./news";

const side = (...rooms: Partial<SideRoom>[]): SideRooms => ({
  others: [],
  rooms: rooms.map((room, n) => ({ number: n + 1, seats: [0], door: "knock", ...room })),
});

describe("news of side rooms", () => {
  it("says who's there when someone goes in, and that they're back when they leave", () => {
    const inside = side({ seats: [0, 1], you: "inside" });
    expect(newsOf(side(), inside)).toEqual([{ what: "inside", who: [0, 1] }]);
    expect(newsOf(inside, side({ seats: [1] }))).toEqual([{ what: "back" }]);
    expect(newsOf(inside, undefined)).toEqual([{ what: "back" }]);
  });

  it("says who comes, goes and knocks where they are, once", () => {
    const was = side({ seats: [0, 1], you: "inside" });
    const now = side({ seats: [0, 2], you: "inside", knocks: [{ seat: 3, waiting: false }] });
    expect(newsOf(was, now)).toEqual([
      { what: "came", who: [2] },
      { what: "went", who: [1] },
      { what: "knocks", who: [3] },
    ]);
    const later = side({ seats: [0, 2], you: "inside", knocks: [{ seat: 3, waiting: true }] });
    expect(newsOf(now, later)).toEqual([]);
  });

  it("says when they're asked in, and what becomes of a knock", () => {
    const asked = side({ seats: [2], you: "asked" });
    expect(newsOf(undefined, asked)).toEqual([{ what: "asked", room: 1, who: [2] }]);
    expect(newsOf(asked, asked)).toEqual([]);
    const you = (standing: SideRoom["you"]) => side({ you: standing! });
    expect(newsOf(you("knocked"), you("waiting"))).toEqual([{ what: "waiting", room: 1 }]);
    expect(newsOf(you("waiting"), you("turned-away"))).toEqual([{ what: "turnedAway", room: 1 }]);
  });

  it("says once that everyone's called back, wherever they are", () => {
    const closing = { ...side({ seats: [1] }), closing: true };
    expect(newsOf(side({ seats: [1] }), closing)).toEqual([{ what: "closing" }]);
    expect(newsOf(closing, closing)).toEqual([]);
  });

  it("has nothing to say of rooms that aren't theirs", () => {
    expect(newsOf(side({ seats: [1] }), side({ seats: [1, 2] }, { seats: [3] }))).toEqual([]);
  });
});
