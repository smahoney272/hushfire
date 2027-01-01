/**
 * The game in progress, kept on this device only. It's written whole after every step, in one
 * go, so closing the app or running out of battery loses nothing.
 *
 * It's kept in IndexedDB, which has room for a long game and its backup later (`M1-1`).
 * IndexedDB writes after a moment, and a page closed in that moment would lose the step, so each
 * step goes first to `localStorage`, at once, and comes out once IndexedDB has it. A step found
 * there when the board opens is newer than IndexedDB's and moves across, as does a game kept
 * before there was IndexedDB. A step too big for `localStorage` goes to IndexedDB alone.
 *
 * Where IndexedDB can't be opened, such as in some private windows, the game stays in
 * `localStorage`, as it was before IndexedDB.
 */

import type { PhoneUse } from "@hushfire/engine";

/** A game as it's kept. */
export interface SavedGame {
  /** What the engine's board saved. It holds every secret. */
  board: string;
  /** The players' names in seat order. The engine never sees them. */
  names: string[];
  /** The room players' phones reach the game through, once the Narrator has opened one. */
  phones?: Phones | undefined;
  /** Whether another device runs it now, so this one doesn't (ADR 0168). */
  moved?: boolean | undefined;
}

/** The room an in-person game is relayed through, and how to back it up (ADR 0037). */
export interface Phones {
  room: string;
  /** The board's key in the room. Whoever has it is the board. */
  key: string;
  /** The backup code, which encrypts the backups and restores the game. */
  code: string;
  /** What players' phones are for. Everything, if it isn't said. The Narrator does the rest by hand. */
  uses?: readonly PhoneUse[] | undefined;
}

const isPhones = (value: unknown): value is Phones => {
  const { room, key, code } = (value ?? {}) as Partial<Phones>;
  return [room, key, code].every((part) => typeof part === "string");
};

/** Where the game is kept on this device. */
export interface GameStore {
  /** The saved game, or `undefined` if there's none. One that can't be read has an empty board. */
  load(): Promise<SavedGame | undefined>;
  /** Keeps the game. Resolves to whether there was room. */
  keep(game: SavedGame): Promise<boolean>;
  /** Deletes the game. */
  forget(): Promise<void>;
  /** Calls `changed` when another tab keeps or deletes the game, until the returned function. */
  follow(changed: () => void): () => void;
}

/** Where `localStorage` keeps a step IndexedDB doesn't have yet, or the game without IndexedDB. */
export const gameKey = "hushfire.in-person.v1";

const database = "hushfire";
const table = "in-person";
const row = "game";
const channel = "hushfire.in-person";

/** Reads the game as it's written, a JSON text, as kept on this device or in a backup. */
export function readSaved(text: string | undefined | null): SavedGame | undefined {
  if (text === undefined || text === null) return undefined;
  try {
    const { board, names, phones, moved } = JSON.parse(text) as Partial<SavedGame>;
    if (typeof board === "string" && Array.isArray(names)) {
      const game = { board, names, ...(moved === true ? { moved } : {}) };
      return isPhones(phones) ? { ...game, phones } : game;
    }
  } catch {
    // Damaged, as below.
  }
  return { board: "", names: [] };
}

let device: GameStore | undefined;

/** The store on this device, the same one each time. */
export function thisDevice(): GameStore {
  return (device ??= deviceStore());
}

/** A store in IndexedDB, or in `localStorage` where IndexedDB can't be opened. */
export function deviceStore(storage: Storage = localStorage): GameStore {
  let opened: Promise<IDBDatabase | undefined> | undefined;
  const db = () =>
    (opened ??= openDatabase(() => {
      // Closed for another tab: the next use opens it again.
      opened = undefined;
    }));
  // One channel, which never hears what it says itself, so a tab follows only the others.
  const others =
    typeof BroadcastChannel === "undefined" ? undefined : new BroadcastChannel(channel);
  const tell = () => others?.postMessage("changed");

  return {
    async load() {
      const ahead = storage.getItem(gameKey);
      if (ahead !== null) {
        // Newer than IndexedDB's, so it moves there. A busy disk can take many seconds, and nobody waits for it.
        void db().then((open) => open && settle(open, ahead, storage));
        return readSaved(ahead);
      }
      const open = await db();
      return open && readSaved(await read(open));
    },
    async keep(game) {
      const text = JSON.stringify(game);
      // At once, before anything is awaited, so a page closed now still has this step.
      let ahead: boolean;
      try {
        storage.setItem(gameKey, text);
        ahead = true;
      } catch {
        // No room. An older step left there would win over this one, so it goes.
        storage.removeItem(gameKey);
        ahead = false;
      }
      const open = await db();
      const kept = open ? await settle(open, text, storage) : ahead;
      if (kept) tell();
      return kept;
    },
    async forget() {
      const open = await db();
      if (open) await remove(open);
      storage.removeItem(gameKey);
      tell();
    },
    follow(changed) {
      const heard = () => changed();
      others?.addEventListener("message", heard);
      // Where there's no IndexedDB, other tabs write to `localStorage` and say so this way too.
      const fromStorage = (event: StorageEvent) => {
        if (event.key === gameKey) changed();
      };
      window.addEventListener("storage", fromStorage);
      return () => {
        others?.removeEventListener("message", heard);
        window.removeEventListener("storage", fromStorage);
      };
    },
  };
}

/**
 * Writes a step to IndexedDB, then takes it out of `localStorage` if nothing newer has gone there
 * meanwhile. Resolves to whether IndexedDB has it.
 */
async function settle(open: IDBDatabase, text: string, storage: Storage) {
  const kept = await write(open, text);
  if (kept && storage.getItem(gameKey) === text) storage.removeItem(gameKey);
  return kept;
}

/** Opens the database, or resolves to `undefined` where there's no IndexedDB to open. */
function openDatabase(closed: () => void): Promise<IDBDatabase | undefined> {
  if (typeof indexedDB === "undefined") return Promise.resolve(undefined);
  return new Promise((resolve) => {
    let opening: IDBOpenDBRequest;
    try {
      opening = indexedDB.open(database, 1);
    } catch {
      resolve(undefined);
      return;
    }
    opening.onupgradeneeded = () => opening.result.createObjectStore(table);
    opening.onsuccess = () => {
      const open = opening.result;
      // Another tab deleting or upgrading the database waits for nobody.
      open.onversionchange = () => {
        open.close();
        closed();
      };
      resolve(open);
    };
    opening.onerror = () => resolve(undefined);
    opening.onblocked = () => resolve(undefined);
  });
}

function read(open: IDBDatabase): Promise<string | undefined> {
  return new Promise((resolve) => {
    try {
      const reading = open.transaction(table).objectStore(table).get(row);
      reading.onsuccess = () =>
        resolve(typeof reading.result === "string" ? reading.result : undefined);
      reading.onerror = () => resolve(undefined);
    } catch {
      resolve(undefined);
    }
  });
}

/** Writes the game, resolving once it's on the device. */
function write(open: IDBDatabase, text: string): Promise<boolean> {
  return change(open, (store) => store.put(text, row));
}

function remove(open: IDBDatabase): Promise<boolean> {
  return change(open, (store) => store.delete(row));
}

function change(open: IDBDatabase, run: (store: IDBObjectStore) => void): Promise<boolean> {
  return new Promise((resolve) => {
    try {
      const writing = open.transaction(table, "readwrite", { durability: "strict" });
      run(writing.objectStore(table));
      writing.oncomplete = () => resolve(true);
      writing.onerror = () => resolve(false);
      writing.onabort = () => resolve(false);
    } catch {
      resolve(false);
    }
  });
}
