import { describe, expect, it } from "vitest";
import { nearestLiving, type TableSeat } from "./model";
import { sampleTable } from "./sample";

const seats: TableSeat[] = sampleTable.seats.map((s) => ({ ...s, status: s.state }));

describe("the sample table", () => {
  it("seats the viewer first", () => {
    expect(seats[0]?.seat).toBe(sampleTable.you);
  });

  it("has neighbours to show round the viewer, past the dead", () => {
    const { before, after, skipped } = nearestLiving(seats, sampleTable.you);
    expect(before?.name).toBe("Wren");
    expect(after?.name).toBe("Kofi");
    expect(skipped.map((s) => s.name)).toEqual(["Lior", "Bo"]);
  });
});
