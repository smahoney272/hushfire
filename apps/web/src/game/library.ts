/**
 * The games this app knows: those that come with it, and those of packs it has fetched
 * (docs/adr/0099-storing-packs.md). One version of a pack is in use at a time: the one whichever screen
 * is open asked for last.
 */
import type { FetchedWords } from "@hushfire/engine/board";
import { builtInGames, type BuiltInGame, type PackWords } from "@hushfire/engine/games";
import { useEffect, useState, useSyncExternalStore } from "react";
import { askServer } from "../shared/ask";
import type { Pack } from "./texts";

/** What a screen needs to know of a game besides its words. */
export type GameFacts = BuiltInGame;

/** Packs fetched already, by fingerprint. What's at a fingerprint never changes while the app is open. */
const fetched = new Map<string, PackWords>();
/** The fetched games in use, by id. */
const inUse = new Map<string, { facts: GameFacts; pack: Pack; from: string }>();
const listeners = new Set<() => void>();
let changes = 0;

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => listeners.delete(listener);
};

/** What's known of a game, if this app has it. */
export const factsOf = (game: string | undefined): GameFacts | undefined =>
  game === undefined
    ? undefined
    : (builtInGames.find(({ id }) => id === game) ?? inUse.get(game)?.facts);

/** Whether a room for this audience can play a game: one for adults needs a room for them alone. */
export const suits = (game: string, audience: string) =>
  audience === "adults-only" || factsOf(game)?.rating !== "adult";

/** The words of a game from a fetched pack. */
export const fetchedPack = (game: string): Pack | undefined => inUse.get(game)?.pack;

/** Whether all of a pack's games are in use in this version. */
function isInUse(fingerprint: string): boolean {
  const games = fetched.get(fingerprint)?.games;
  return games?.every(({ id }) => inUse.get(id)?.from === fingerprint) ?? false;
}

/** Something else on the network can answer in the server's place. */
const isWords = (value: Partial<PackWords> | null): value is PackWords =>
  Array.isArray(value?.games) && typeof value.text === "object";

/** Has a pack's games played in this version, fetching it first if need be. Says whether it could. */
export async function putInUse(fingerprint: string): Promise<boolean> {
  let words = fetched.get(fingerprint);
  if (!words) {
    const path = `/api/packs/${encodeURIComponent(fingerprint)}/words`;
    const answer = await askServer<Partial<PackWords> | null, unknown>(path);
    if (!answer.ok || !isWords(answer.value)) return false;
    words = answer.value;
  }
  registerWords(fingerprint, words);
  return true;
}

/** Has a pack's games worded in this version from now on. */
export function registerWords(fingerprint: string, words: PackWords) {
  fetched.set(fingerprint, words);
  if (isInUse(fingerprint)) return;
  for (const facts of words.games) {
    const pack = { text: words.text, title: facts.title };
    inUse.set(facts.id, { facts, pack, from: fingerprint });
  }
  changes += 1;
  for (const listener of listeners) listener();
}

/** A fetched game's words, for a window that hasn't fetched them. Nothing for one that comes with the app. */
export function wordsOf(game: string): FetchedWords | undefined {
  const fingerprint = inUse.get(game)?.from;
  const words = fingerprint === undefined ? undefined : fetched.get(fingerprint);
  return fingerprint !== undefined && words ? { fingerprint, words } : undefined;
}

/** A pack's texts by language, if it's been fetched. */
export const textOf = (fingerprint: string): PackWords["text"] | undefined =>
  fetched.get(fingerprint)?.text;

/** Whether packs are ready to word games with, and trying again if they couldn't be fetched. */
export interface Fetching {
  at: "ready" | "fetching" | "failed";
  retry: () => void;
}

/** Fetches these packs, by fingerprint, and draws the screen again once their games can be worded. */
export function usePacks(fingerprints: readonly string[]): Fetching {
  useSyncExternalStore(subscribe, () => changes);
  const wanted = fingerprints.join(" ");
  const [failed, setFailed] = useState<string>();
  const [tries, setTries] = useState(0);
  useEffect(() => {
    let live = true;
    const each = wanted.split(" ").filter((fingerprint) => fingerprint !== "");
    void Promise.all(each.map(putInUse)).then((ready) => {
      if (live && ready.includes(false)) setFailed(wanted);
    });
    return () => {
      live = false;
    };
  }, [wanted, tries]);
  const retry = () => {
    setFailed(undefined);
    setTries((n) => n + 1);
  };
  if (fingerprints.every(isInUse)) return { at: "ready", retry };
  return { at: failed === wanted ? "failed" : "fetching", retry };
}
