/** Opening a room for an in-person game's phones, and restoring a game from its backup (ADR 0037). */
import type { Aid } from "@hushfire/engine";
import type { Shown } from "@hushfire/engine/board";
import { suits } from "../../game/library";
import { openRoom } from "../../room/api";
import type { Born, JoinError, Restored } from "../../room/generated/protocol";
import { readSaved, type Phones, type SavedGame } from "../storage";
import { keysOf, newCode, open, tidyCode } from "./backup";
import { backupPath } from "./usePhones";

/** What became of opening a room for phones. */
export type Opened = { phones: Phones } | { refused: JoinError };

/**
 * Opens a room for a game's phones, as its Narrator, with a new backup code. `name` is what
 * players see the Narrator called, and `without` the aids their phones don't have.
 */
export async function openPhones(
  { game, modifiers, changes }: Pick<Shown, "game" | "modifiers" | "changes">,
  name: string,
  born: Born,
  without: Aid[],
): Promise<Opened> {
  const code = newCode();
  const keys = await keysOf(code);
  if (!keys) return { refused: "unavailable" };
  const opened = await openRoom({
    who: { name },
    born,
    game,
    modifiers,
    ...(changes ? { changes } : {}),
    without,
    relay: { proof: keys.proof },
    // A game for adults needs a room for them alone. Otherwise, whoever rooms here are usually for.
    ...(suits(game, "mixed") ? {} : { audience: "adults-only" }),
  });
  if ("refused" in opened) return opened;
  return { phones: { room: opened.joined.room, key: opened.joined.key, code } };
}

/** The room in an invite link, or the room itself if that's what was typed. */
export function roomOf(typed: string): string | undefined {
  const text = typed.trim();
  const found = /\/online\/([^/?#\s]+)/.exec(text)?.[1] ?? text;
  return /^[0-9a-f]{32}$/.test(found) ? found : undefined;
}

/** Asks about a room's game with the proof from its backup code. */
const withProof = (path: string, proof: string) =>
  fetch(path, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ proof }),
  });

/** Whether a room and its backup are still kept, whoever runs its game now. */
export async function isStillThere({ room, code }: Phones): Promise<boolean> {
  const keys = await keysOf(code);
  if (!keys) return false;
  try {
    return (await withProof(`/api/rooms/${room}/restore/check`, keys.proof)).ok;
  } catch {
    return false;
  }
}

/** What became of restoring a game. */
export type Restoring =
  | { game: SavedGame }
  /** The link or the code is wrong. */
  | { refused: "wrong-code" }
  /** The code restored the room, but there's no backup in it yet, or it can't be read. */
  | { refused: "no-backup" }
  | { refused: "unavailable" };

/**
 * Restores a game from its room's link and its backup code. The room's board is this device from
 * now on, and the old one is told so.
 */
export async function restoreGame(link: string, typed: string): Promise<Restoring> {
  const room = roomOf(link);
  const code = tidyCode(typed);
  const keys = code && (await keysOf(code));
  if (!room || !code || !keys) return { refused: "wrong-code" };
  try {
    const response = await withProof(`/api/rooms/${room}/restore`, keys.proof);
    if (response.status === 404) return { refused: "wrong-code" };
    if (!response.ok) return { refused: "unavailable" };
    const { key } = (await response.json()) as Restored;
    const backup = await fetch(backupPath(room), {
      headers: { authorization: `Bearer ${key}` },
    });
    if (backup.status === 204) return { refused: "no-backup" };
    if (!backup.ok) return { refused: "unavailable" };
    const text = await open(keys.key, new Uint8Array(await backup.arrayBuffer()));
    const found = readSaved(text);
    if (!found?.board) return { refused: "no-backup" };
    return { game: { ...found, phones: { ...found.phones, room, key, code } } };
  } catch {
    return { refused: "unavailable" };
  }
}
