import type { ChangeProblem } from "@hushfire/engine/board";
import type { TFunction } from "i18next";
import type { Wording } from "../wording";

/** Why a setup can't be played, in words, with the player counts that share a reason together. */
export function sayProblems(
  problems: readonly ChangeProblem[],
  t: TFunction,
  wording: Wording,
): string[] {
  const role = (id: string) => wording.name("role", id);
  const said: string[] = [];
  const tooFew: number[] = [];
  const nobody = new Map<string, number[]>();
  for (const problem of problems) {
    if ("too-few" in problem) tooFew.push(problem["too-few"]);
    else if ("nobody" in problem) {
      const { category, players } = problem.nobody;
      nobody.set(category, [...(nobody.get(category) ?? []), players]);
    } else if ("required" in problem) {
      said.push(t("game.setup.problem.required", { role: role(problem.required) }));
    } else if ("needs" in problem) {
      const { role: kept, needs } = problem.needs;
      said.push(t("game.setup.problem.needs", { role: role(kept), needs: role(needs) }));
    } else if ("no-copies" in problem) {
      said.push(t("game.setup.problem.noCopies", { role: role(problem["no-copies"]) }));
    } else if ("players" in problem) said.push(t("game.setup.problem.players"));
    else if ("total" in problem) said.push(t("game.setup.problem.total", problem.total));
    // Something the pack no longer has.
    else said.push(t("game.setup.problem.gone"));
  }
  const numbers = (players: number[]) => wording.list(players.map(String));
  for (const [category, players] of nobody) {
    const named = { category: wording.name("category", category), players: numbers(players) };
    said.push(t("game.setup.problem.nobody", named));
  }
  if (tooFew.length > 0) said.push(t("game.setup.problem.tooFew", { players: numbers(tooFew) }));
  return [...new Set(said)];
}
