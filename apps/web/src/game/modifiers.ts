import type { GameModifier } from "@hushfire/engine/games";
import { factsOf } from "./library";

/** The modifiers a game can be started with, in the pack's order. */
export const modifiersFor = (game: string): readonly GameModifier[] =>
  factsOf(game)?.modifiers ?? [];

/** Which of the chosen modifiers this one can't be played with. */
export const clashes = ({ excludes }: GameModifier, chosen: readonly string[]) =>
  excludes.filter((id) => chosen.includes(id));
