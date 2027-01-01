/** What a player writes for themself in a room. It stays on this device, and is never sent (ADR 0097). */
import type { SeatId } from "@hushfire/engine";
import { useCallback, useEffect, useState } from "react";

/** What someone thinks a player is. */
export interface Mark {
  of: "role" | "team";
  name: string;
  /** They're certain, not only suspicious. */
  sure: boolean;
}

/** What they've noted about one seat. */
export interface SeatNotes {
  words?: string;
  mark?: Mark;
}

/** What they've noted in one game. */
export interface Notes {
  words?: string;
  seats: Partial<Record<SeatId, SeatNotes>>;
}

/** Where they're kept: each room's, the last written in first. */
export const notesKey = "hushfire.notes.v1";

/** The most letters in one note. */
export const longest = 1000;

/** Older rooms' notes are forgotten past this many. */
const most = 10;

interface RoomNotes {
  room: string;
  /** Which of the room's games they're about. */
  game?: number;
  notes: Notes;
}

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

const isWords = (value: unknown) => value === undefined || typeof value === "string";

const isMark = (value: unknown) =>
  value === undefined ||
  (isObject(value) &&
    (value.of === "role" || value.of === "team") &&
    typeof value.name === "string" &&
    typeof value.sure === "boolean");

const isKept = (value: unknown): value is RoomNotes =>
  isObject(value) &&
  typeof value.room === "string" &&
  (value.game === undefined || typeof value.game === "number") &&
  isObject(value.notes) &&
  isWords(value.notes.words) &&
  isObject(value.notes.seats) &&
  Object.values(value.notes.seats).every((s) => isObject(s) && isWords(s.words) && isMark(s.mark));

function allNotes(): RoomNotes[] {
  try {
    const kept = JSON.parse(localStorage.getItem(notesKey) ?? "[]") as unknown;
    return Array.isArray(kept) ? kept.filter(isKept) : [];
  } catch {
    return [];
  }
}

function keep(all: RoomNotes[]) {
  try {
    localStorage.setItem(notesKey, JSON.stringify(all.slice(0, most)));
  } catch {
    // No room on the device. They last until the page is closed.
  }
}

/** Forgets what was noted in a room, once they've left it. */
export const forgetNotes = (room: string) => keep(allNotes().filter((r) => r.room !== room));

/** This device's notes in one of a room's games, and a way to change them. The room's next game starts with none. */
export function useNotes(room: string, game: number | undefined) {
  const load = () => ({
    room,
    game,
    notes: allNotes().find((r) => r.room === room && r.game === game)?.notes ?? { seats: {} },
  });
  const [held, setHeld] = useState(load);
  let now = held;
  if (held.room !== room || held.game !== game) {
    now = load();
    setHeld(now);
  }
  useEffect(() => {
    const all = allNotes();
    const still = all.filter((r) => r.room !== room || r.game === game);
    if (game !== undefined && still.length < all.length) keep(still);
  }, [room, game]);
  const change = useCallback(
    (notes: Notes) => {
      setHeld({ room, game, notes });
      const others = allNotes().filter((r) => r.room !== room);
      keep([{ room, ...(game === undefined ? {} : { game }), notes }, ...others]);
    },
    [room, game],
  );
  return { notes: now.notes, change };
}
