import type { Seat } from "@hushfire/engine";
import { defaultGame } from "@hushfire/engine/games";
import { factsOf } from "./library";
import type { Wording } from "./wording";

/** The states a player can be in, such as silenced (ADR 0081). */
export const statesFor = (game: string = defaultGame): readonly string[] =>
  factsOf(game)?.states ?? [];

/** The states the table has been told a seat is in. */
export const statesOf = (seat: Seat): string[] =>
  seat.revealed.flatMap(({ fact, value }) =>
    fact.startsWith("state-") && typeof value === "object" && "yes-no" in value && value["yes-no"]
      ? [fact.slice("state-".length)]
      : [],
  );

/** Those states in words, for beside a player's name. */
export const statesInWords = (seat: Seat, wording: Wording): string[] =>
  statesOf(seat).map((state) => wording.name("state", state));
