import type { Name } from "@hushfire/engine";
import { factsOf } from "../game/library";

/** The team each player was last on, by where they'll sit, for the teams this game has (ADR 0084). */
export function lastTeamsFor(
  game: string,
  names: readonly string[],
  teams: Readonly<Record<string, Name>>,
): Record<number, Name> {
  const played = factsOf(game)?.teams ?? [];
  const bySeat: Record<number, Name> = {};
  names.forEach((name, seat) => {
    const team = Object.hasOwn(teams, name) ? teams[name] : undefined;
    if (team !== undefined && played.includes(team)) bySeat[seat] = team;
  });
  return bySeat;
}
