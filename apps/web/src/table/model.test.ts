import type { Seat as ProjectedSeat, Table, Vote } from "@hushfire/engine";
import { describe, expect, it } from "vitest";
import { fromProjection, nearestLiving, type TableSeat } from "./model";

const projected = (seat: number, alive = true): ProjectedSeat => ({
  seat,
  alive,
  badges: [],
  revealed: [],
});

const table = (seats: ProjectedSeat[], vote?: Vote): Table => ({
  status: "playing",
  seats,
  roles: [],
  deadlines: [],
  ...(vote ? { vote } : {}),
});

const vote = (nominee: number, voted: number[], open = true): Vote => ({
  nominee,
  voters: [],
  ballots: voted.map((seat) => ({ seat })),
  totals: [],
  rule: "more-than-half",
  open,
});

const names = ["Ana", "Ben", "Cai", "Dee", "Eli"];
const words = {
  name: (seat: number) => names[seat] ?? "?",
  status: (seat: ProjectedSeat, state: string) => `${state} ${seat.seat}`,
};

describe("the table model", () => {
  it("puts the viewer first and goes clockwise from them", () => {
    const model = fromProjection(table([0, 1, 2, 3, 4].map((s) => projected(s))), {
      ...words,
      you: 3,
    });
    expect(model.seats.map((s) => s.name)).toEqual(["Dee", "Eli", "Ana", "Ben", "Cai"]);
    expect(model.you).toBe(3);
  });

  it("starts from the first seat for a viewer without one, such as the Narrator", () => {
    const model = fromProjection(table([0, 1, 2].map((s) => projected(s))), words);
    expect(model.seats.map((s) => s.seat)).toEqual([0, 1, 2]);
    expect(model.you).toBeUndefined();
  });

  it("shows who is dead, on the block and has voted, and says it in words", () => {
    const at = table([projected(0), projected(1, false), projected(2), projected(3)], vote(2, [0]));
    const states = fromProjection(at, words).seats.map((s) => [s.state, s.status]);
    expect(states).toEqual([
      ["voted", "voted 0"],
      ["dead", "dead 1"],
      ["on-the-block", "on-the-block 2"],
      ["alive", "alive 3"],
    ]);
  });

  it("forgets the vote once it closes", () => {
    const at = table([projected(0), projected(1)], vote(1, [0], false));
    expect(fromProjection(at, words).seats.map((s) => s.state)).toEqual(["alive", "alive"]);
  });

  it("lets the Narrator's truth say who lives", () => {
    const at = table([projected(0), projected(1)]);
    const model = fromProjection(at, { ...words, alive: (seat) => seat !== 0 });
    expect(model.seats.map((s) => s.state)).toEqual(["dead", "alive"]);
  });
});

const seat = (id: number, dead = false): TableSeat => ({
  seat: id,
  name: `Seat ${id}`,
  state: dead ? "dead" : "alive",
  status: dead ? "Dead" : "Alive",
});

describe("nearest living neighbours", () => {
  it("skip the dead in both directions and wrap round the circle", () => {
    const seats = [seat(0), seat(1, true), seat(2), seat(3, true), seat(4, true)];
    const { before, after, skipped } = nearestLiving(seats, 0);
    expect(before?.seat).toBe(2);
    expect(after?.seat).toBe(2);
    expect(skipped.map((s) => s.seat)).toEqual([4, 3, 1]);
  });

  it("find the nearest on each side", () => {
    const { before, after } = nearestLiving([seat(0), seat(1), seat(2), seat(3)], 0);
    expect(before?.seat).toBe(3);
    expect(after?.seat).toBe(1);
  });

  it("find nobody when everyone else is dead", () => {
    expect(nearestLiving([seat(0), seat(1, true)], 0)).toEqual({ skipped: [] });
  });

  it("find nobody for a seat that isn't at the table", () => {
    expect(nearestLiving([seat(0), seat(1)], 9)).toEqual({ skipped: [] });
  });
});
