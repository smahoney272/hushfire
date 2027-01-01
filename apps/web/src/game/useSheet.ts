/** What a game's roles do, from its pack on this device (docs/adr/0101-exact-rules-text.md). */
import type { Engine, RoleSheet } from "@hushfire/engine/board";
import { useEffect, useState } from "react";
import { askInstance, lastKnown } from "../instance/useInstanceNow";
import { loadOnDevice, type LoadEngine } from "../shared/loadEngine";
import { wordsOf } from "./library";
import { addPacks } from "./onDevice";

export type LoadedSheet =
  { at: "loading" } | { at: "failed" } | { at: "unknown" } | { at: "ready"; sheet: RoleSheet };

function sheetOf(engine: Engine, game: string): RoleSheet | undefined {
  try {
    return engine.sheet(game);
  } catch {
    return undefined;
  }
}

/** A game's sheet: in the version whichever screen is open plays, or else the one this instance has. */
async function findSheet(engine: Engine, game: string): Promise<RoleSheet | undefined> {
  const playing = wordsOf(game)?.fingerprint;
  if (playing !== undefined) await addPacks(engine, [playing]);
  const known = sheetOf(engine, game);
  if (known) return known;
  const { content } = (await askInstance()) ?? lastKnown();
  await addPacks(engine, content.packs ?? []);
  return sheetOf(engine, game);
}

/** A game's role sheet, made on this device once it's wanted. */
export function useSheet(
  game: string,
  { load = loadOnDevice, wanted = true }: { load?: LoadEngine; wanted?: boolean } = {},
): LoadedSheet {
  const [loaded, setLoaded] = useState<LoadedSheet>({ at: "loading" });
  useEffect(() => {
    if (!wanted) return undefined;
    let gone = false;
    load()
      .then((engine) => findSheet(engine, game))
      .then(
        (sheet) => {
          if (!gone) setLoaded(sheet ? { at: "ready", sheet } : { at: "unknown" });
        },
        () => {
          if (!gone) setLoaded({ at: "failed" });
        },
      );
    return () => {
      gone = true;
    };
  }, [load, game, wanted]);
  return loaded;
}
