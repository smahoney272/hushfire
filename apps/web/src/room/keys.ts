/** The rooms this device is in, with the key that proves who it is in each. */

/** A room this device is in. */
export interface JoinedRoom {
  room: string;
  /** Whoever has it is this person. It's sent only to the server, and never shown. */
  key: string;
  /** The name they joined with. */
  name: string;
  /** They watch it, so `room` is the end of its watch link. */
  watches?: true;
}

/** Where they're kept. */
export const roomsKey = "hushfire.rooms.v1";

/** Older rooms are forgotten past this many. */
const most = 10;

/** The rooms, newest first. */
export function joinedRooms(storage: Storage = localStorage): JoinedRoom[] {
  try {
    const rooms = JSON.parse(storage.getItem(roomsKey) ?? "[]") as unknown;
    return Array.isArray(rooms) ? rooms.filter(isJoined) : [];
  } catch {
    return [];
  }
}

const isJoined = (value: unknown): value is JoinedRoom => {
  const { room, key, name } = (value ?? {}) as Partial<JoinedRoom>;
  return [room, key, name].every((part) => typeof part === "string");
};

const keep = (rooms: JoinedRoom[], storage: Storage) => {
  try {
    storage.setItem(roomsKey, JSON.stringify(rooms.slice(0, most)));
  } catch {
    // No room on the device. They can play until they close the page.
  }
};

/** Keeps a room just joined. */
export function rememberRoom(joined: JoinedRoom, storage: Storage = localStorage): void {
  keep([joined, ...joinedRooms(storage).filter((r) => r.room !== joined.room)], storage);
}

/** Forgets a room that has closed. */
export function forgetRoom(room: string, storage: Storage = localStorage): void {
  keep(
    joinedRooms(storage).filter((r) => r.room !== room),
    storage,
  );
}
