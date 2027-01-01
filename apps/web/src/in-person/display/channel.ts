/**
 * A second window on the Narrator's device that shows the table to the room, such as on a TV. The board sends it
 * only the public view, built by the engine for someone with no seat, so there's no secret in that window to
 * find. It never opens the saved game.
 */
import type { Line, Name, View, ViewUpdate } from "@hushfire/engine";
import type { Engine, FetchedWords } from "@hushfire/engine/board";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Clock } from "../../board/Countdown";
import { registerWords, wordsOf } from "../../game/library";
import type { Playing } from "../useInPersonGame";

/** What the whole table may see, and how to word it. */
export interface Displayed {
  view: View;
  lines: Line[];
  /** The words written in the game that everyone may read. */
  texts?: ViewUpdate["texts"];
  names: string[];
  game: string;
  /** The game's words, if they don't come with the app. This window knows nothing it isn't sent. */
  words?: FetchedWords;
  modifiers: Name[];
  timer: Clock | null;
}

/**
 * A display wants the table, a board has opened, or a board has something to show. `null` once its game or its
 * window has closed.
 */
type Message = "wanted" | "board" | { table: Displayed | null };

const channelName = "hushfire.table-display.v1";

const open = () =>
  typeof BroadcastChannel === "undefined" ? undefined : new BroadcastChannel(channelName);

/** Whether this browser can show the table in another window. */
export const canDisplay = () => typeof BroadcastChannel !== "undefined";

/** The game as the whole table may see it. */
export function publicTable(engine: Engine, { board, shown, names }: Playing): Displayed | null {
  const update = engine.relay().catchUp(board, undefined, null);
  if (!update) return null;
  const { view, lines, texts } = update;
  const { game, modifiers, timer } = shown;
  const words = wordsOf(game);
  return {
    view,
    lines,
    ...(texts ? { texts } : {}),
    names,
    game,
    ...(words ? { words } : {}),
    modifiers,
    timer,
  };
}

/** Keeps any display that's open up to date with the board. */
export function useSendToDisplay(engine: Engine, game: Playing) {
  const latest = useRef(game);
  const channel = useRef<BroadcastChannel>(undefined);
  // Nothing is worked out for a display until one asks.
  const [wanted, setWanted] = useState(false);
  useLayoutEffect(() => {
    latest.current = game;
  });
  useEffect(() => {
    const opened = open();
    channel.current = opened;
    let closing = false;
    const send = (message: Message) => opened?.postMessage(message);
    if (opened)
      opened.onmessage = ({ data }: MessageEvent<Message>) => {
        // A window that's closing still hears the display ask whether anyone else has the board.
        if (data !== "wanted" || closing) return;
        setWanted(true);
        send({ table: publicTable(engine, latest.current) });
      };
    // A display that's already open asks again, such as after the board was reloaded.
    const here = () => {
      closing = false;
      send("board");
    };
    const gone = () => {
      closing = true;
      send({ table: null });
    };
    here();
    // Closing a window doesn't take its screens down first.
    window.addEventListener("pageshow", here);
    window.addEventListener("pagehide", gone);
    return () => {
      window.removeEventListener("pageshow", here);
      window.removeEventListener("pagehide", gone);
      gone();
      opened?.close();
    };
  }, [engine]);
  const { shown, names } = game;
  useEffect(() => {
    if (!wanted) return;
    const message: Message = { table: publicTable(engine, latest.current) };
    channel.current?.postMessage(message);
  }, [engine, wanted, shown, names]);
}

/** What the board last sent this window. Nothing while no board is open. */
export function useDisplayed(): Displayed | null {
  const [table, setTable] = useState<Displayed | null>(null);
  useEffect(() => {
    const opened = open();
    if (!opened) return undefined;
    const ask = () => {
      const wanted: Message = "wanted";
      opened.postMessage(wanted);
    };
    opened.onmessage = ({ data }: MessageEvent<Message>) => {
      if (data === "board") ask();
      if (typeof data !== "object") return;
      const words = data.table?.words;
      if (words) registerWords(words.fingerprint, words.words);
      setTable(data.table);
      // Another window may still have the board.
      if (!data.table) ask();
    };
    ask();
    return () => opened.close();
  }, []);
  return table;
}
