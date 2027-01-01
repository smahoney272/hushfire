/**
 * What this device remembers about the age screen (safety.md section 2). It never keeps the month
 * and year someone gave: only that it was turned away, and from which rooms.
 *
 * A device turned away for being too young can't try again for a day. That's a speed bump, not a
 * wall: anyone can clear the browser's storage. The server checks every age itself.
 */
import type { Born } from "../room/generated/protocol";

/** Where it's kept. */
export const ageKey = "hushfire.age.v1";

/** How long a device turned away waits before it can try again, in milliseconds. */
export const wait = 24 * 60 * 60 * 1000;

/** The oldest anyone is taken to be, in years, as the server takes it. */
const oldest = 120;

interface Remembered {
  /** When this device can try again, in milliseconds since 1970. */
  until?: number;
  /** Rooms this device was turned away from. */
  rooms?: string[];
}

const read = (storage: Storage): Remembered => {
  try {
    const value = JSON.parse(storage.getItem(ageKey) ?? "{}") as unknown;
    if (typeof value !== "object" || value === null) return {};
    const { until, rooms } = value as Remembered;
    return {
      ...(typeof until === "number" ? { until } : {}),
      ...(Array.isArray(rooms) ? { rooms: rooms.filter((r) => typeof r === "string") } : {}),
    };
  } catch {
    return {};
  }
};

const write = (remembered: Remembered, storage: Storage) => {
  try {
    storage.setItem(ageKey, JSON.stringify(remembered));
  } catch {
    // No room on the device. The server still refuses.
  }
};

/** Whether this device was turned away from playing here, and still has to wait. */
export function isTurnedAway(now = Date.now(), storage: Storage = localStorage): boolean {
  const { until } = read(storage);
  return until !== undefined && until > now;
}

/** Notes that this device was turned away from playing here. */
export function turnAway(now = Date.now(), storage: Storage = localStorage): void {
  write({ ...read(storage), until: now + wait }, storage);
}

/** Whether this device was turned away from a room. */
export function isTurnedAwayFrom(room: string, storage: Storage = localStorage): boolean {
  return read(storage).rooms?.includes(room) ?? false;
}

/** Notes that this device was turned away from a room. The last 20 are kept. */
export function turnAwayFrom(room: string, storage: Storage = localStorage): void {
  const remembered = read(storage);
  const rooms = [room, ...(remembered.rooms ?? []).filter((r) => r !== room)].slice(0, 20);
  write({ ...remembered, rooms }, storage);
}

/**
 * Reads a month and year of birth as typed, or `undefined` if it can't be one: not a month, not a
 * four-digit year, still to come, or more than 120 years ago. Nothing here depends on how old
 * that makes someone.
 */
export function readBorn(month: string, year: string, today = new Date()): Born | undefined {
  if (!/^\d{1,2}$/.test(month) || !/^\d{4}$/.test(year.trim())) return undefined;
  const born = { year: Number(year.trim()), month: Number(month) };
  const now = { year: today.getUTCFullYear(), month: today.getUTCMonth() + 1 };
  const later = born.year > now.year || (born.year === now.year && born.month > now.month);
  if (born.month < 1 || born.month > 12 || later || now.year - born.year > oldest) return undefined;
  return born;
}
