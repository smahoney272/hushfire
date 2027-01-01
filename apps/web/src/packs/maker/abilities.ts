import type { NewRole, Pattern } from "../generated/maker";
import { newRule } from "./rules";

export type Kind = Pattern["is"];

/**
 * How the form treats each thing a role can do. The server's `Pattern` is the list of them, so one
 * added there doesn't compile here until the form has it.
 */
const kinds: Record<Kind, { turn: boolean; asks: boolean; start: (team: string) => Pattern }> = {
  "learn-team": { turn: true, asks: true, start: () => ({ is: "learn-team", once: false }) },
  "learn-role": { turn: true, asks: true, start: () => ({ is: "learn-role", once: false }) },
  "count-neighbours": {
    turn: true,
    asks: false,
    start: (team) => ({ is: "count-neighbours", team }),
  },
  kill: { turn: true, asks: true, start: () => ({ is: "kill", once: true }) },
  protect: { turn: true, asks: true, start: () => ({ is: "protect", once: false }) },
  judged: { turn: true, asks: true, start: () => ({ is: "judged", once: true }) },
  tough: { turn: false, asks: false, start: () => ({ is: "tough", once: true }) },
  seems: { turn: false, asks: false, start: (team) => ({ is: "seems", team }) },
  votes: { turn: false, asks: false, start: () => ({ is: "votes", count: "two" }) },
  missed: { turn: false, asks: false, start: () => ({ is: "missed" }) },
  rule: { turn: false, asks: false, start: newRule },
};

/** The most a role can do. */
const most = 3;

/** Whether it uses the one turn a role has at night. A rule does if night sets it off. */
export const hasTurn = (ability: Pattern) =>
  ability.is === "rule" ? ability.when.is === "night" : kinds[ability.is].turn;
/** Whether a role is asked something at night. */
export const isAsked = ({ abilities }: NewRole) => abilities.some(({ is }) => kinds[is].asks);

/** What else a role could do: nothing twice but rules, and only one thing at night. */
export function couldAdd({ abilities }: NewRole): Kind[] {
  if (abilities.length >= most) return [];
  const busy = abilities.some(hasTurn);
  return (Object.keys(kinds) as Kind[]).filter(
    (kind) =>
      kind === "rule" || (!(busy && kinds[kind].turn) && !abilities.some(({ is }) => is === kind)),
  );
}

export const startOf = (kind: Kind, team: string): Pattern => kinds[kind].start(team);
