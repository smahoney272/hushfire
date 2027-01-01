import type { SeatId } from "@hushfire/engine";

/** Somewhere on the screen, in pixels. */
export interface Point {
  x: number;
  y: number;
}

/** How far a pointer goes before it's dragging and not pressing, in pixels. */
const SLACK = 8;

/** Whether a pointer that went from one point to another is dragging. */
export const isDrag = (from: Point, to: Point) => Math.hypot(to.x - from.x, to.y - from.y) > SLACK;

/**
 * Which gap of a circle of seats a point is towards, from its middle: the place of the seat before it, going
 * clockwise from the top.
 */
export function gapAt(point: Point, middle: Point, seats: number): number {
  const turn = Math.atan2(point.x - middle.x, middle.y - point.y) / (2 * Math.PI);
  return Math.floor((((turn % 1) + 1) % 1) * seats) % seats;
}

/** Where a seat is on the screen. */
interface SeatBox {
  seat: SeatId;
  box: { left: number; right: number; top: number; bottom: number };
}

/** The seat a point is on. Where two overlap, it's the one whose middle is nearer. */
export function seatUnder(point: Point, seats: readonly SeatBox[]): SeatId | undefined {
  const { x, y } = point;
  const away = ({ box }: SeatBox) =>
    Math.hypot((box.left + box.right) / 2 - x, (box.top + box.bottom) / 2 - y);
  return seats
    .filter(({ box }) => x >= box.left && x <= box.right && y >= box.top && y <= box.bottom)
    .sort((a, b) => away(a) - away(b))[0]?.seat;
}

/** Whom a seat dropped in a gap would sit after. Nothing if that's where they sit already. */
export function dropAfter(
  seats: readonly SeatId[],
  dragged: SeatId,
  gap: number,
): SeatId | undefined {
  const at = seats.indexOf(dragged);
  const before = (at + seats.length - 1) % seats.length;
  return gap === at || gap === before ? undefined : seats[gap];
}
