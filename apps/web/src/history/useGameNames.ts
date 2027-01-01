import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { builtInGames } from "@hushfire/engine/games";
import { usePacks } from "../game/library";
import { createWording, gameTitle, type Wording } from "../game/wording";
import type { GamePlayed } from "../spaces/generated/protocol";

/** What games, and what's in them, are called. */
export interface GameNames {
  title: (game: string) => string;
  wording: (game: string) => Wording;
}

const builtIn = new Set(builtInGames.map(({ id }) => id));

/** Names for these games, the latest first, in the version of its pack each was last played in. */
export function useGameNames(games: readonly GamePlayed[]): GameNames {
  const { i18n } = useTranslation();
  const { language } = i18n;
  const packs = new Map<string, string>();
  for (const { game, pack } of games) {
    if (pack !== null && !builtIn.has(game) && !packs.has(game)) packs.set(game, pack);
  }
  const { at } = usePacks([...new Set(packs.values())]);
  return useMemo(() => {
    const made = new Map<string, Wording>();
    return {
      title: (game) => gameTitle(game, language),
      wording: (game) => {
        const wording = made.get(game) ?? createWording(() => "", game, language);
        made.set(game, wording);
        return wording;
      },
    };
    // Packs that have just arrived are worded afresh.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [language, at]);
}
