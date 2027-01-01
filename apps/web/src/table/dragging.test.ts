import { describe, expect, it } from "vitest";
import { dropAfter, gapAt, isDrag, seatUnder } from "./dragging";

const middle = { x: 100, y: 100 };

describe("dragging a seat round the circle", () => {
  it("takes a small slip for a press", () => {
    expect(isDrag(middle, { x: 104, y: 103 })).toBe(false);
    expect(isDrag(middle, { x: 110, y: 100 })).toBe(true);
  });

  it("finds the gap a point is towards, clockwise from the top", () => {
    // Four seats: at the top, right, bottom and left.
    expect(gapAt({ x: 170, y: 30 }, middle, 4)).toBe(0);
    expect(gapAt({ x: 170, y: 170 }, middle, 4)).toBe(1);
    expect(gapAt({ x: 30, y: 170 }, middle, 4)).toBe(2);
    expect(gapAt({ x: 30, y: 30 }, middle, 4)).toBe(3);
  });

  it("seats them after whoever is before that gap", () => {
    expect(dropAfter([3, 1, 4, 0], 3, 1)).toBe(1);
    expect(dropAfter([3, 1, 4, 0], 4, 3)).toBe(0);
  });

  it("changes nothing on either side of where they sit", () => {
    expect(dropAfter([3, 1, 4, 0], 1, 1)).toBeUndefined();
    expect(dropAfter([3, 1, 4, 0], 1, 0)).toBeUndefined();
    expect(dropAfter([3, 1, 4, 0], 3, 3)).toBeUndefined();
  });
});

it("drops a marker on the seat it's over, or the nearer of two that overlap", () => {
  const box = (left: number, top: number) => ({ left, top, right: left + 40, bottom: top + 40 });
  const seats = [
    { seat: 0, box: box(0, 0) },
    { seat: 1, box: box(30, 0) },
  ];
  expect(seatUnder({ x: 10, y: 10 }, seats)).toBe(0);
  expect(seatUnder({ x: 33, y: 20 }, seats)).toBe(0);
  expect(seatUnder({ x: 38, y: 20 }, seats)).toBe(1);
  expect(seatUnder({ x: 10, y: 50 }, seats)).toBeUndefined();
});
