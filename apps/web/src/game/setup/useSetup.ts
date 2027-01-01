import type { ChangeProblem, Dealing, SetupChanges } from "@hushfire/engine/board";
import { useEffect, useState } from "react";
import { loadOnDevice, type LoadEngine } from "../../shared/loadEngine";
import { wordsOf } from "../library";
import { addPacks } from "../onDevice";

/** A setup and its changes, as someone is choosing them. */
export interface SetupPick {
  changes: SetupChanges;
  /** Whether it can be played with them. */
  playable: boolean;
}

const asItIs: SetupPick = { changes: {}, playable: true };

/** The changes picked for a game before it starts. Each game keeps its own while someone looks at others. */
export function useSetupPicks(game: string): [SetupPick, (next: SetupPick, of?: string) => void] {
  const [picks, setPicks] = useState<Partial<Record<string, SetupPick>>>({});
  return [picks[game] ?? asItIs, (next, of = game) => setPicks({ ...picks, [of]: next })];
}

/** What the engine on this device says about a game's setup. */
export interface Setup {
  dealing: Dealing;
  /** Everything that stops it being played with these changes. */
  problems: (changes: SetupChanges) => ChangeProblem[];
}

export type LoadedSetup =
  { at: "loading" } | { at: "failed" } | { at: "ready"; game: string; setup: Setup };

/** Reads a game's setup with the engine on this device. */
export async function readSetup(load: LoadEngine, game: string): Promise<Setup> {
  const engine = await load();
  const pack = wordsOf(game)?.fingerprint;
  if (pack !== undefined) await addPacks(engine, [pack]);
  return {
    dealing: engine.dealing(game),
    problems: (changes) => engine.changeProblems(game, changes),
  };
}

/** A game's setup, read on this device once it's wanted. */
export function useSetup(
  game: string,
  { load = loadOnDevice, wanted }: { load?: LoadEngine | undefined; wanted: boolean },
): LoadedSetup {
  const [loaded, setLoaded] = useState<LoadedSetup>({ at: "loading" });
  useEffect(() => {
    if (!wanted) return undefined;
    let gone = false;
    void readSetup(load, game)
      .then((setup): LoadedSetup => ({ at: "ready", game, setup }))
      .catch((): LoadedSetup => ({ at: "failed" }))
      .then((next) => {
        if (!gone) setLoaded(next);
      });
    return () => {
      gone = true;
    };
  }, [load, game, wanted]);
  // Another game's setup is no use while this one's is read.
  return loaded.at === "ready" && loaded.game !== game ? { at: "loading" } : loaded;
}
