/** Games from fetched packs, played by the engine on this device. */
import type { Board, Engine } from "@hushfire/engine/board";
import { useEffect, useState } from "react";
import { useInstanceNow, type InstanceNow } from "../instance/useInstanceNow";
import { registerWords } from "./library";
import { dropPack, keepPacks, takePack } from "./shelf";

/** Adds packs to the engine, and words their games. Says whether it has them all. */
export async function addPacks(engine: Engine, fingerprints: readonly string[]): Promise<boolean> {
  const added = await Promise.all(
    fingerprints.map(async (fingerprint) => {
      const document = await takePack(fingerprint);
      if (document === undefined) return false;
      try {
        registerWords(fingerprint, engine.add(fingerprint, document));
        return true;
      } catch {
        // Something else answered in the server's place, or it needs a later version of the app.
        await dropPack(fingerprint);
        return false;
      }
    }),
  );
  return !added.includes(false);
}

/** Words a board's game by the pack it carries, in the version it began with. */
export function wordBoard(board: Board): Board {
  const found = board.words();
  if (found) registerWords(found.fingerprint, found.words);
  return board;
}

/** Keeps the packs this instance's games need on this device, ready to play offline. */
export function useKeptPacks(): InstanceNow {
  const now = useInstanceNow();
  const wanted = (now.content.packs ?? []).join(" ");
  useEffect(() => {
    void keepPacks(wanted === "" ? [] : wanted.split(" "));
  }, [wanted]);
  return now;
}

/** Adds packs to the engine once there is one. Says whether any couldn't be got. */
export function useAddedPacks(engine: Engine | undefined, fingerprints: readonly string[]) {
  const wanted = fingerprints.join(" ");
  const [tried, setTried] = useState<{ wanted: string; all: boolean }>();
  useEffect(() => {
    if (!engine || wanted === "") return undefined;
    let live = true;
    void addPacks(engine, wanted.split(" ")).then((all) => {
      if (live) setTried({ wanted, all });
    });
    return () => {
      live = false;
    };
  }, [engine, wanted]);
  return { missing: tried?.wanted === wanted && !tried.all };
}
