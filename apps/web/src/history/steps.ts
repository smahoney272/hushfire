import type { FactValue, Moment, SeatId, Table, Told, TrueSeat } from "@hushfire/engine";

/** Whose side a game is looked at from: what everyone saw, how it really was, or what one player knew. */
export type Side = "table" | "truth" | SeatId;

/** The moments that changed something from one side, by where they are in the game. */
export const momentsFor = (moments: readonly Moment[], side: Side): number[] =>
  moments.flatMap(({ table, lines, told }, at) =>
    side === "truth" || table || lines.length > 0 || told.some(({ seat }) => seat === side)
      ? [at]
      : [],
  );

/** How things stood after a moment. */
export interface Standing {
  table: Table | undefined;
  truth: readonly TrueSeat[] | undefined;
  /** What the player whose side it is had been told by then. */
  told: Told[];
}

export function standingAt(moments: readonly Moment[], at: number, side: Side): Standing {
  const sofar = moments.slice(0, at + 1);
  return {
    table: sofar.findLast(({ table }) => table)?.table,
    truth: sofar.findLast(({ truth }) => truth)?.truth,
    told: sofar.flatMap(({ told }) =>
      told.filter(({ seat }) => seat === side).map(({ what }) => what.told),
    ),
  };
}

/** The names of someone's role and side that are known from one side. Later news replaces earlier. */
export function knownOf({ truth, told }: Standing, seat: SeatId, side: Side): FactValue[] {
  if (side === "table") return [];
  if (side === "truth") return truth?.find((one) => one.seat === seat)?.facts ?? [];
  return (["role", "team"] as const).flatMap((fact) => {
    const last = told.findLast(
      (one) => one.fact === fact && one.about !== "game" && one.about.seat === seat,
    );
    return last ? [{ fact, value: last.value }] : [];
  });
}
