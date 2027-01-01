/** What the games someone ran add up to, for them alone (docs/adr/0155-narrator-insights.md). */
import type { YourGame } from "../spaces/generated/protocol";
import { count, eveningOf, type Counted } from "./stats";

/** How often a side won, or nobody did. */
export interface Outcome {
  /** The side's id, or nothing for a game nobody won. */
  side: string | null;
  wins: number;
}

/** How the games with one setup came out. */
export interface SetupRan {
  game: string;
  /** What it's called, if it's in the directory. */
  setup: string | null;
  games: number;
  /** The games that a side won or nobody did, and not those won on points. */
  decided: number;
  /** The most often first. A side that has never won isn't there. */
  outcomes: Outcome[];
}

export interface RanStats {
  ran: number;
  days: number;
  games: Counted<string>[];
  /** How many played, the fewest first. */
  sizes: Counted<number>[];
  setups: SetupRan[];
  /** Whoever has come to more than one, as their places in the list of people. */
  regulars: Counted<number>[];
}

const setupOf = ({ game, setup }: YourGame) => JSON.stringify([game, setup]);

/** Adds up those of these games that they ran. */
export function ranStatsOf(all: readonly YourGame[]): RanStats {
  const ran = all.filter(({ ended }) => ended === null);
  return {
    ran: ran.length,
    days: new Set(ran.map(({ started_at }) => eveningOf(started_at).getTime())).size,
    games: count(
      ran.map(({ game }) => game),
      (game) => game,
    ),
    sizes: count(
      ran.map(({ players }) => players),
      String,
    ).sort((a, b) => a.what - b.what),
    setups: count(ran, setupOf).map(({ what, games }) => {
      const decided = ran.filter(
        (one) => setupOf(one) === setupOf(what) && (one.drawn || one.sides.length > 0),
      );
      const won = decided.flatMap((one): (string | null)[] => (one.drawn ? [null] : one.sides));
      return {
        game: what.game,
        setup: what.setup,
        games,
        decided: decided.length,
        outcomes: count(won, String).map(({ what: side, games: wins }) => ({ side, wins })),
      };
    }),
    regulars: count(
      ran.flatMap(({ with: others }) => others),
      String,
    ).filter(({ games }) => games > 1),
  };
}
