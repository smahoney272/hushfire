/**
 * The board's side of players' phones (ADR 0037): the room it reaches them through, what it sends
 * them after every step, the answers they give, and the encrypted backup.
 *
 * Everything sent is built on this device for one seat, or for the public view, by the engine's
 * relay. The Narrator's truth is never sent, and the backup is encrypted here with a key from the
 * backup code, which never leaves the device.
 */
import type { Outcome, PromptAnswer, SeatId } from "@hushfire/engine";
import type { Engine, Relay } from "@hushfire/engine/board";
import { useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import type { OnPhones } from "../../board/telling";
import { RoomConnection, type RoomState } from "../../room/connection";
import type { Relaying } from "../../room/generated/protocol";
import type { Phones } from "../storage";
import { savedText, type Playing } from "../useInPersonGame";
import { keysOf, seal } from "./backup";

/** How long after a step its backup is sent, in milliseconds, so quick steps send one. */
const settle = 1000;

/** What the board knows of the room. */
export interface PhonesState {
  room: RoomState;
  /** Whether the last backup reached the server. `undefined` until one is sent. */
  backedUp?: boolean | undefined;
}

/** Where a backup is kept. */
export const backupPath = (room: string) => `/api/rooms/${encodeURIComponent(room)}/backup`;

/** Sends a backup, sealed with the code's key. Resolves to whether the server kept it. */
export async function sendBackup(phones: Phones, text: string): Promise<boolean> {
  const keys = await keysOf(phones.code);
  if (!keys) return false;
  try {
    const response = await fetch(backupPath(phones.room), {
      method: "PUT",
      headers: {
        authorization: `Bearer ${phones.key}`,
        "content-type": "application/octet-stream",
      },
      body: await seal(keys.key, text),
    });
    return response.ok;
  } catch {
    return false;
  }
}

/** What to send phones, from the board as it stands. */
function relaying(game: Playing, updates: Relaying["updates"]): Relaying {
  const { view } = game.shown.update;
  const timer = game.shown.timer;
  return {
    updates,
    seats: view.table.seats.map((s) => s.seat),
    night: view.table.night !== undefined,
    deadlines: timer && timer.endsAt !== null ? [{ id: timer.id, endsAt: timer.endsAt }] : [],
  };
}

/**
 * Keeps the board's room open while `game` has one, sends phones what changed after each step,
 * takes their answers with `answerFor`, and backs the game up.
 */
export function usePhones(
  engine: Engine,
  game: Playing,
  answerFor: (seat: SeatId, answer: PromptAnswer) => Outcome,
) {
  const { phones } = game;
  const room = phones?.room;
  const key = phones?.key;
  const connection = useMemo(
    () => (room && key ? new RoomConnection(room, { key }) : undefined),
    [room, key],
  );
  const uses = phones?.uses;
  // Another relay when what phones are for changes, which sends every phone its whole screen again.
  const relay = useMemo<Relay | undefined>(
    () => (connection ? engine.relay(uses) : undefined),
    [engine, connection, uses],
  );
  const state = useSyncExternalStore(
    connection?.subscribe ?? noSubscribe,
    connection?.state ?? noState,
  );

  // The latest of everything, for the connection's callbacks.
  const latest = useRef({ game, answerFor });
  useLayoutEffect(() => {
    latest.current = { game, answerFor };
  });

  useEffect(() => {
    if (!connection || !relay) return;
    const send = (updates: Relaying["updates"]) =>
      connection.relay(relaying(latest.current.game, updates));
    connection.serve({
      answer: (seat, answer) => latest.current.answerFor(seat, answer),
      catchUp: (seat) => {
        const { board } = latest.current.game;
        const update = relay.catchUp(board, seat, null);
        if (update) send([{ ...(seat === undefined ? {} : { seat }), update }]);
      },
      opened: () => send(relay.update(latest.current.game.board)),
    });
  }, [connection, relay]);

  // After every step, while connected. What changes while it isn't goes when it's back.
  const { shown } = game;
  const open = state.link === "open";
  useEffect(() => {
    if (!connection || !relay || !open) return;
    const updates = relay.update(latest.current.game.board);
    if (updates.length > 0) connection.relay(relaying(latest.current.game, updates));
  }, [connection, relay, open, shown]);

  // The backup, a moment after each step.
  const [backedUp, setBackedUp] = useState<boolean>();
  useEffect(() => {
    if (!phones) return;
    const timer = setTimeout(() => {
      void sendBackup(phones, savedText(latest.current.game)).then(setBackedUp);
    }, settle);
    return () => clearTimeout(timer);
  }, [phones, shown, open]);

  // Whose phone is connected, and which of the things they've been told it shows.
  const people = open ? state.table?.room.people : undefined;
  const onPhones = useMemo<OnPhones>(() => {
    const connected = (people ?? []).filter((person) => person.connected);
    return new Map(connected.map(({ seat }) => [seat, relay?.told(game.board, seat) ?? []]));
  }, [people, relay, game]);

  return { onPhones, connection, state: { room: state, backedUp } satisfies PhonesState };
}

const noSubscribe = () => () => {};
const idle: RoomState = { link: "connecting" };
const noState = () => idle;
