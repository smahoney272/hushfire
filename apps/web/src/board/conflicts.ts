import type { SeatId, ToldTruth } from "@hushfire/engine";

/** A fact someone has been told that can only be one thing at a time. */
type Single = "role" | "team";

/** What someone has been told about one seat that can't all be true at once. */
export interface Conflict {
  about: SeatId;
  fact: Single;
  /** Everything they were told it is, the first first. */
  values: string[];
}

/** Where what someone has been told doesn't agree. It says so, and not which is wrong: a role can also change. */
export function conflictsIn(told: readonly ToldTruth[]): Conflict[] {
  const found = new Map<string, Conflict>();
  for (const { told: each } of told) {
    const { about, fact, value } = each;
    if (about === "game" || (fact !== "role" && fact !== "team")) continue;
    if (typeof value !== "object" || !("name" in value)) continue;
    const key = `${fact}-${about.seat}`;
    const conflict = found.get(key) ?? { about: about.seat, fact, values: [] };
    if (!conflict.values.includes(value.name)) conflict.values.push(value.name);
    found.set(key, conflict);
  }
  return [...found.values()].filter(({ values }) => values.length > 1);
}

/** The other roles someone has been told a seat has, which telling them this one would go against. */
export function goesAgainst(told: readonly ToldTruth[], about: SeatId, role: string): string[] {
  const roles = told.flatMap(({ told: { about: whom, fact, value } }) =>
    whom !== "game" &&
    whom.seat === about &&
    fact === "role" &&
    typeof value === "object" &&
    "name" in value
      ? [value.name]
      : [],
  );
  return [...new Set(roles)].filter((other) => other !== role);
}
