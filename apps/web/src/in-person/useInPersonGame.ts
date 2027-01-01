import type { Action, Board, Engine, Shown, SetupChanges, Wish } from "@hushfire/engine/board";
import type { Name, Outcome, PromptAnswer, SeatId } from "@hushfire/engine";
import { useCallback, useEffect, useRef, useState } from "react";
import { now } from "../board/Countdown";
import { wordBoard } from "../game/onDevice";
import type { LoadEngine } from "../shared/loadEngine";
import { thisDevice, type GameStore, type Phones, type SavedGame } from "./storage";

/** What's remembered of the games before, until this page is closed. */
export interface Before {
  /** The team each person was last on, by name. */
  teams: Readonly<Record<string, Name>>;
  /** Whether the last game spread teams around. */
  spread: boolean;
}

/** A game being played. */
export interface Playing {
  board: Board;
  shown: Shown;
  names: string[];
  /** The room players' phones reach the game through, if the Narrator opened one. */
  phones?: Phones | undefined;
  /** Whether the last step is safely on the device, as far as is known yet. */
  kept: boolean;
}

/** What's kept of a game being played. */
const saved = ({ board, names, phones }: Playing): SavedGame => ({
  board: board.save(),
  names,
  ...(phones ? { phones } : {}),
});

/** The game as it's written, on this device or in a backup. */
export const savedText = (game: Playing) => JSON.stringify(saved(game));

/** Where the board is. */
export type Stage =
  | { at: "loading" }
  /** The engine didn't load, such as on a browser that's too old. */
  | { at: "failed" }
  /** There's a saved game that can't be opened. */
  | { at: "unreadable"; engine: Engine }
  | { at: "starting"; engine: Engine; names: string[]; before?: Before }
  /** Another device runs the game now. This is as far as this one got. */
  | { at: "moved"; engine: Engine; game: SavedGame }
  | { at: "playing"; engine: Engine; game: Playing };

async function reopen(engine: Engine, store: GameStore): Promise<Stage> {
  const found = await store.load();
  if (!found) return { at: "starting", engine, names: [] };
  if (found.moved) return { at: "moved", engine, game: found };
  let board: Board;
  try {
    board = wordBoard(engine.open(found.board));
  } catch {
    return { at: "unreadable", engine };
  }
  const game: Playing = {
    board,
    shown: board.show(),
    names: found.names,
    phones: found.phones,
    kept: true,
  };
  // Written words go after 30 days, from this device too.
  if (board.forget(now())) game.kept = await store.keep(saved({ ...game, shown: board.show() }));
  return { at: "playing", engine, game: { ...game, shown: board.show() } };
}

/**
 * Runs the one in-person game on this device, and keeps it after every step. Tests give their
 * own store.
 */
export function useInPersonGame(load: LoadEngine, store: GameStore = thisDevice()) {
  const [stage, setStage] = useState<Stage>({ at: "loading" });
  const latest = useRef(stage);
  const move = useCallback((next: Stage) => {
    latest.current = next;
    setStage(next);
  }, []);

  const before = useRef<Before>({ teams: {}, spread: false });

  // Each write is numbered, and only the last one's result is shown: they land in order.
  const writes = useRef(0);
  /** Keeps the game, then says whether it was kept, if nothing has happened since. */
  const keep = useCallback(
    (game: Playing) => {
      const { board } = game;
      const write = (writes.current += 1);
      void store.keep(saved(game)).then((kept) => {
        const { current } = latest;
        if (write !== writes.current || current.at !== "playing") return;
        if (current.game.board !== board || current.game.kept === kept) return;
        move({ ...current, game: { ...current.game, kept } });
      });
    },
    [store, move],
  );

  useEffect(() => {
    let gone = false;
    load()
      .then(async (engine) => {
        const next = await reopen(engine, store);
        if (!gone) move(next);
      })
      .catch(() => {
        if (!gone) move({ at: "failed" });
      });
    return () => {
      gone = true;
    };
  }, [load, store, move]);

  // The same game open in another tab: follow it, so neither overwrites the other.
  useEffect(
    () =>
      store.follow(() => {
        const { current } = latest;
        if (!("engine" in current)) return;
        void reopen(current.engine, store).then((next) => {
          // Only if nothing has happened here meanwhile.
          if (latest.current === current) move(next);
        });
      }),
    [store, move],
  );

  const start = useCallback(
    (
      game: string,
      names: string[],
      modifiers: string[],
      wishes: Record<number, Wish>,
      changes: SetupChanges,
      lastTeams?: Record<number, Name>,
    ) => {
      const { current } = latest;
      if (!("engine" in current)) return;
      const { engine } = current;
      const last = lastTeams ?? {};
      const begun = engine.start(game, names.length, now(), modifiers, wishes, changes, last);
      before.current = { ...before.current, spread: lastTeams !== undefined };
      const board = wordBoard(begun);
      // Asks the browser not to clear the game when it's short of room. It may say no.
      if ("storage" in navigator) void navigator.storage.persist().catch(() => false);
      const playing = { board, shown: board.show(), names, kept: true };
      move({ at: "playing", engine: current.engine, game: playing });
      keep(playing);
    },
    [move, keep],
  );

  /** Does something. Returns the reason if the rules refuse it. */
  const act = useCallback(
    (action: Action): Name | undefined => {
      const { current } = latest;
      if (current.at !== "playing") return undefined;
      const outcome = current.game.board.act(action, now());
      if (outcome !== "accepted") return outcome.refused.reason;
      const game = { ...current.game, shown: current.game.board.show() };
      move({ at: "playing", engine: current.engine, game });
      keep(game);
      return undefined;
    },
    [move, keep],
  );

  /** Takes an answer given on a player's phone, for their seat (ADR 0037). */
  const answerFor = useCallback(
    (seat: SeatId, answer: PromptAnswer): Outcome => {
      const { current } = latest;
      if (current.at !== "playing") return { refused: { reason: "not-now" } };
      const outcome = current.game.board.answerFor(seat, answer, now());
      if (outcome !== "accepted") return outcome;
      const game = { ...current.game, shown: current.game.board.show() };
      move({ at: "playing", engine: current.engine, game });
      keep(game);
      return outcome;
    },
    [move, keep],
  );

  /** Keeps the room players' phones reach the game through, or forgets it. */
  const setPhones = useCallback(
    (phones: Phones | undefined) => {
      const { current } = latest;
      if (current.at !== "playing") return;
      const game = { ...current.game, phones };
      move({ at: "playing", engine: current.engine, game });
      keep(game);
    },
    [move, keep],
  );

  /**
   * Carries on a game that another device ran, in place of anything on this one. Says whether it
   * could be opened.
   */
  const restore = useCallback(
    (found: SavedGame): boolean => {
      const { current } = latest;
      if (!("engine" in current)) return false;
      let board: Board;
      try {
        board = wordBoard(current.engine.open(found.board));
        board.takeOver();
      } catch {
        return false;
      }
      const game = {
        board,
        shown: board.show(),
        names: found.names,
        phones: found.phones,
        kept: true,
      };
      move({ at: "playing", engine: current.engine, game });
      keep(game);
      return true;
    },
    [move, keep],
  );

  /** Stops running the game, because another device does now. */
  const giveUp = useCallback(() => {
    const { current } = latest;
    if (current.at !== "playing") return;
    const game = { ...saved(current.game), moved: true };
    writes.current += 1;
    move({ at: "moved", engine: current.engine, game });
    void store.keep(game);
  }, [store, move]);

  /**
   * Seats someone new after a seat, or first, and keeps their name with their seat. Returns the
   * reason if the rules refuse it.
   */
  const join = useCallback(
    (name: string, after: SeatId | null): Name | undefined => {
      const { current } = latest;
      if (current.at !== "playing") return undefined;
      const { board, shown, names } = current.game;
      const before = new Set(shown.update.view.table.seats.map((s) => s.seat));
      const outcome = board.act({ join: { after } }, now());
      if (outcome !== "accepted") return outcome.refused.reason;
      const next = board.show();
      // Their seat is the one that wasn't at the table before. Going back over a join and
      // seating someone else gives the same number to them, so their name replaces the first.
      const seat = next.update.view.table.seats.find((s) => !before.has(s.seat))?.seat;
      const length = seat === undefined ? names.length : Math.max(names.length, seat + 1);
      const named = Array.from({ length }, (_, i) => (i === seat ? name : (names[i] ?? "")));
      const game = { ...current.game, shown: next, names: named };
      move({ at: "playing", engine: current.engine, game });
      keep(game);
      return undefined;
    },
    [move, keep],
  );

  /** Deletes the game, and goes back to the start with the same names. */
  const leave = useCallback(() => {
    const { current } = latest;
    if (!("engine" in current)) return;
    writes.current += 1;
    void store.forget();
    const names = "game" in current ? current.game.names : [];
    if (current.at === "playing") {
      const played = Object.entries(current.game.board.teams());
      const teams = played.flatMap(([seat, team]) => {
        const name = names[Number(seat)];
        return name ? [[name, team] as const] : [];
      });
      // Whoever sat this one out is still down as what they were before.
      const known = { ...before.current.teams, ...Object.fromEntries(teams) };
      before.current = { ...before.current, teams: known };
    }
    move({ at: "starting", engine: current.engine, names, before: before.current });
  }, [store, move]);

  return { stage, start, act, join, leave, answerFor, setPhones, restore, giveUp };
}
