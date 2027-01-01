/** What someone's games add up to, for their own dashboard (docs/adr/0151-your-games-and-what-others-see.md). */
import type { YourGame } from "../spaces/generated/protocol";

/** Something, and how many games it was in. */
export interface Counted<T> {
  what: T;
  games: number;
}

/** A role or a side, which only means something in its own game. */
export interface InGame {
  game: string;
  name: string;
}

/** How a side did, in the games someone ended on it. */
export interface SideWon extends InGame {
  games: number;
  wins: number;
  /** From 0 to 100, or nothing while there are too few games to say. */
  rate: number | undefined;
}

export interface Stats {
  played: number;
  ran: number;
  days: number;
  /** Every month from the first game to the last, the latest first. */
  months: Counted<Date>[];
  sides: SideWon[];
  roles: Counted<InGame>[];
  games: Counted<string>[];
  setups: Counted<InGame>[];
  /** Names, as their places in the list of people. */
  people: Counted<number>[];
}

/** The fewest games a win rate says anything about. */
export const enough = 5;
/** The most months drawn at once. */
const mostMonths = 24;

/** The evening a game was on, as the date it began: one started after midnight was still the night before's. */
export function eveningOf(seconds: number): Date {
  const at = new Date(seconds * 1000);
  at.setHours(at.getHours() - 5);
  return new Date(at.getFullYear(), at.getMonth(), at.getDate());
}

/** Counts these, the most first, and in the order they came where they're level. */
export function count<T>(all: readonly T[], keyOf: (one: T) => string): Counted<T>[] {
  const found = new Map<string, Counted<T>>();
  for (const what of all) {
    const key = keyOf(what);
    const so = found.get(key);
    if (so) so.games += 1;
    else found.set(key, { what, games: 1 });
  }
  return [...found.values()].sort((a, b) => b.games - a.games);
}

const inGame = ({ game, name }: InGame) => `${game} ${name}`;

function monthsOf(evenings: readonly Date[]): Counted<Date>[] {
  const firsts = evenings.map((day) => new Date(day.getFullYear(), day.getMonth(), 1).getTime());
  if (firsts.length === 0) return [];
  const [first, last] = [Math.min(...firsts), new Date(Math.max(...firsts))];
  const months = [];
  for (let back = 0; back < mostMonths; back += 1) {
    const what = new Date(last.getFullYear(), last.getMonth() - back, 1);
    if (what.getTime() < first) break;
    months.push({ what, games: firsts.filter((each) => each === what.getTime()).length });
  }
  return months;
}

/** Adds up these games. */
export function statsOf(games: readonly YourGame[]): Stats {
  const evenings = games.map(({ started_at }) => eveningOf(started_at));
  const played = games.flatMap((each) => (each.ended ? [{ ...each, ended: each.ended }] : []));
  const ran = games.filter(({ ended }) => ended === null);
  const onSide = played.flatMap(({ game, ended }) =>
    ended.side === null ? [] : [{ game, name: ended.side, won: ended.won }],
  );
  const named = (each: InGame) => inGame(each);
  const itself = (each: string) => each;
  return {
    played: played.length,
    ran: ran.length,
    days: new Set(evenings.map((day) => day.getTime())).size,
    months: monthsOf(evenings),
    sides: count(onSide, named).map(({ what: { game, name }, games: from }) => {
      const wins = onSide.filter((one) => one.won && one.game === game && one.name === name).length;
      const rate = from < enough ? undefined : Math.round((wins / from) * 100);
      return { game, name, games: from, wins, rate };
    }),
    roles: count(
      played.flatMap(({ game, ended }) =>
        ended.role === null ? [] : [{ game, name: ended.role }],
      ),
      named,
    ),
    games: count(
      played.map(({ game }) => game),
      itself,
    ),
    setups: count(
      played.flatMap(({ game, setup }) => (setup === null ? [] : [{ game, name: setup }])),
      named,
    ),
    people: count(
      games.flatMap(({ with: others }) => others),
      String,
    ),
  };
}

/** How far back to look. */
export const periods = ["always", "year", "quarter"] as const;
export type Period = (typeof periods)[number];

/** Those of a game, if one is named, since the start of a period that ends now. */
export function narrowed(
  games: readonly YourGame[],
  { game, period, now }: { game: string; period: Period; now: Date },
): YourGame[] {
  const since = new Date(now);
  since.setMonth(since.getMonth() - (period === "year" ? 12 : 3));
  const from = period === "always" ? 0 : since.getTime() / 1000;
  return games.filter((each) => (game === "" || each.game === game) && each.started_at >= from);
}
