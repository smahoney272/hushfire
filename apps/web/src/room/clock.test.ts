import type { Deadline, View } from "@hushfire/engine";
import { describe, expect, it } from "vitest";
import { clockOf } from "./clock";
import type { RoomState } from "./connection";

/** A room whose table lists `deadlines`, with the server's ends for the running ones. */
function room(deadlines: Deadline[], ends: Record<string, number>): RoomState {
  const view = { table: { deadlines } } as unknown as View;
  return {
    link: "open",
    game: { view, lines: [], place: "seat-0" as never, texts: {} },
    table: {
      room: {
        people: [],
        deadlines: Object.entries(ends).map(([id, endsAt]) => ({ id, endsAt })),
        now: 1000,
      },
      receivedAt: 5000,
    },
  };
}

describe("the timer an online screen shows", () => {
  it("is the running one that ends first, by this device's clock", () => {
    const state = room(
      [
        { id: "choice-countdown", seconds: 20, paused: false },
        { id: "day-timer", seconds: 300, paused: false },
      ],
      { "day-timer": 1300, "choice-countdown": 1020 },
    );
    expect(clockOf(state)).toEqual({ id: "choice-countdown", left: 20, endsAt: 5020 });
  });

  it("passes over a paused one while another runs, and shows it when none does", () => {
    const paused = { id: "day-timer", seconds: 300, paused: true };
    const running = { id: "choice-countdown", seconds: 20, paused: false };
    expect(clockOf(room([running, paused], { "choice-countdown": 1010 }))?.id).toBe(
      "choice-countdown",
    );
    expect(clockOf(room([paused], {}))).toEqual({ id: "day-timer", left: undefined, endsAt: null });
    expect(clockOf(room([], {}))).toBeUndefined();
  });
});
