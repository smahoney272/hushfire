/**
 * What the Narrator has still to tell players. Everything a seat is told reaches the Narrator's
 * view as soon as it's released, so whatever is new there is due. What the deal tells players is
 * left out: they read that from the roles card.
 */
import type { NarratorSeat, SeatId } from "@hushfire/engine";

/** One thing a seat was told: its position in that seat's list. */
export interface Due {
  seat: SeatId;
  item: number;
}

/**
 * The seats whose player has the game on their phone, each with which of the things they've been told it shows, as
 * positions in that list.
 */
export type OnPhones = ReadonlyMap<SeatId, readonly number[]>;

/** What the board has seen, and what's still to tell. */
export interface Telling {
  /** How many things each seat had been told. */
  seen: ReadonlyMap<SeatId, number>;
  /** Still to tell, oldest first. */
  due: Due[];
  /** What the last change added, to read out. A new list only when something was added. */
  fresh: Due[];
}

const none: Due[] = [];

/**
 * What's due now the seats are these. Gives back `before` itself when nothing changed, so it can be
 * kept in state. With nothing before, nothing is due: the board starts from what it sees.
 */
export function track(before: Telling | undefined, seats: NarratorSeat[]): Telling {
  const seen = new Map(seats.map((s) => [s.seat, s.told.length]));
  if (!before) return { seen, due: none, fresh: none };
  const same =
    seen.size === before.seen.size && seats.every((s) => before.seen.get(s.seat) === s.told.length);
  if (same) return before;

  const added: Due[] = [];
  for (const { seat, told, you } of seats) {
    const was = before.seen.get(seat) ?? told.length;
    const dealing = you.prompts.some((p) => p.label === "see-role");
    if (dealing) continue;
    for (let item = was; item < told.length; item += 1) added.push({ seat, item });
  }
  // Going back can take away what was told.
  const kept = before.due.filter(({ seat, item }) => item < (seen.get(seat) ?? 0));
  return {
    seen,
    due: added.length > 0 || kept.length < before.due.length ? [...kept, ...added] : before.due,
    fresh: added.length > 0 ? added : before.fresh,
  };
}

/** Takes one thing off the list, once it's been told. */
export function markTold(telling: Telling, { seat, item }: Due): Telling {
  return { ...telling, due: telling.due.filter((d) => d.seat !== seat || d.item !== item) };
}

const storageKey = "hushfire.board.v1";

/** How the Narrator likes the board, kept on this device. */
export interface BoardDisplay {
  /** Whether the board shows what to tell each player as soon as it's due. */
  tell: boolean;
  /** Whether it points out what players have been told that doesn't agree. */
  hints: boolean;
  /** Whether this device calls the night out loud at a real table. Off unless it was turned on. */
  calls: boolean;
}

/** Reads the board's display settings, with each on unless it was turned off. */
export function loadDisplay(storage: Storage = localStorage): BoardDisplay {
  try {
    const saved = JSON.parse(storage.getItem(storageKey) ?? "{}") as Partial<BoardDisplay>;
    return {
      tell: saved.tell !== false,
      hints: saved.hints !== false,
      calls: saved.calls === true,
    };
  } catch {
    // A corrupt entry falls back to the defaults.
    return { tell: true, hints: true, calls: false };
  }
}

/** Keeps the board's display settings on this device. */
export function saveDisplay(display: BoardDisplay, storage: Storage = localStorage): void {
  try {
    storage.setItem(storageKey, JSON.stringify(display));
  } catch {
    // With no room to keep it, the setting lasts until the page closes.
  }
}
