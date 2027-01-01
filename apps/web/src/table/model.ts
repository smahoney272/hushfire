/**
 * The table view model ([table.md section 5](../../../../docs/design/table.md#5-the-table-screen)):
 * the seats as one viewer may see them, built from their projection. Every view of the table (the
 * circle, the list, the strip around a seat) reads this model and nothing else, so adding a view
 * touches neither the engine nor the other views.
 */
import type { Seat as ProjectedSeat, SeatId, Table } from "@hushfire/engine";
import type { FactionKind, SeatState } from "@hushfire/ui";

/** One seat, as the viewer may see it. */
export interface TableSeat {
  seat: SeatId;
  name: string;
  pronouns?: string;
  /** What the seat's token shows. Always said in `status` too. */
  state: SeatState;
  /** Everything the viewer may know about the seat, in words: "On the block · 1 vote left". */
  status: string;
  /** A faction the viewer knows, or has pinned as a guess. */
  faction?: { kind: FactionKind; suspected: boolean };
}

/** The seats in order, clockwise from the viewer's own, or from the first for the Narrator. */
export interface TableModel {
  seats: TableSeat[];
  /** The viewer's seat, if they have one. */
  you?: SeatId;
}

/** What a screen tells the model: whose seat it is, and how to say things. */
export interface ModelWords {
  /** The viewer's seat. */
  you?: SeatId | undefined;
  name: (seat: SeatId) => string;
  /** A seat's status in words, starting from its state. */
  status: (seat: ProjectedSeat, state: SeatState) => string;
  /** Who is really alive, where the viewer knows better than the public record (the Narrator). */
  alive?: (seat: SeatId) => boolean;
}

/** Builds the model from a projection's table. */
export function fromProjection(table: Table, words: ModelWords): TableModel {
  const open = table.vote?.open ? table.vote : undefined;
  const seats = table.seats.map((seat): TableSeat => {
    const alive = words.alive ? words.alive(seat.seat) : seat.alive;
    const state: SeatState = !alive
      ? "dead"
      : open?.nominee === seat.seat
        ? "on-the-block"
        : open?.ballots.some((b) => b.seat === seat.seat)
          ? "voted"
          : "alive";
    return {
      seat: seat.seat,
      name: words.name(seat.seat),
      state,
      status: words.status(seat, state),
    };
  });
  return clockwiseFrom({ seats, ...(words.you === undefined ? {} : { you: words.you }) });
}

/** Turns the seats so the viewer's comes first; the order round the table stays the same. */
export function clockwiseFrom(model: TableModel): TableModel {
  const at = model.seats.findIndex((s) => s.seat === model.you);
  if (at <= 0) return model;
  return { ...model, seats: [...model.seats.slice(at), ...model.seats.slice(0, at)] };
}

/** Who sits nearest on each side of a seat, skipping the dead, and who was skipped. */
export interface Neighbours {
  before?: TableSeat;
  after?: TableSeat;
  skipped: TableSeat[];
}

/** Finds the nearest living seat on each side of `seat`, going round the circle. */
export function nearestLiving(seats: readonly TableSeat[], seat: SeatId): Neighbours {
  const at = seats.findIndex((s) => s.seat === seat);
  if (at < 0) return { skipped: [] };
  const skipped: TableSeat[] = [];
  const walk = (step: 1 | -1): TableSeat | undefined => {
    for (let k = 1; k < seats.length; k += 1) {
      const next = seats[(at + step * k + seats.length * k) % seats.length];
      if (!next) return undefined;
      if (next.state !== "dead") return next;
      if (!skipped.includes(next)) skipped.push(next);
    }
    return undefined;
  };
  const before = walk(-1);
  const after = walk(1);
  return {
    ...(before && before.seat !== seat ? { before } : {}),
    ...(after && after.seat !== seat ? { after } : {}),
    skipped: before && before.seat !== seat ? skipped : [],
  };
}

/** Where someone sits, seen from another seat. */
export type Beside = "livingBefore" | "before" | "here" | "after" | "livingAfter";

/**
 * A seat with whoever sits next to it, and the nearest living player on each side when that's someone
 * else, clockwise. Nobody is there twice, so a small table's strip is shorter.
 */
export function nearby(
  seats: readonly TableSeat[],
  seat: SeatId,
): { beside: Beside; seat: TableSeat }[] {
  const at = seats.findIndex((s) => s.seat === seat);
  if (at < 0) return [];
  const next = (step: 1 | -1) => seats[(at + step + seats.length) % seats.length];
  const living = nearestLiving(seats, seat);
  // The closest first, so that's what someone who'd be there twice is called.
  const found = new Map<SeatId, { beside: Beside; seat: TableSeat }>();
  const places: [Beside, TableSeat | undefined][] = [
    ["here", seats[at]],
    ["before", next(-1)],
    ["after", next(1)],
    ["livingBefore", living.before],
    ["livingAfter", living.after],
  ];
  for (const [beside, who] of places) {
    if (who && !found.has(who.seat)) found.set(who.seat, { beside, seat: who });
  }
  const order: Beside[] = ["livingBefore", "before", "here", "after", "livingAfter"];
  return [...found.values()].sort((a, b) => order.indexOf(a.beside) - order.indexOf(b.beside));
}
