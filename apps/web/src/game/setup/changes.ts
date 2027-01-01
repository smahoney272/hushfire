import type { Dealing, SetupChanges } from "@hushfire/engine/board";

/** The numbers of players a setup is for, fewest first. */
export const playerCounts = ({ counts }: Dealing): number[] =>
  Object.keys(counts)
    .map(Number)
    .sort((a, b) => a - b);

/** Whether anything is changed. */
export const isChanged = (changes: SetupChanges) => Object.keys(changes).length > 0;

/** The same entries without one of them. */
function dropped<T>(record: Record<string, T> | undefined, key: string): Record<string, T> {
  return Object.fromEntries(Object.entries(record ?? {}).filter(([k]) => k !== key));
}

type Loose = { [K in keyof SetupChanges]: SetupChanges[K] | undefined };

/** Leaves out whatever changes nothing, so a setup put back as it was is the pack's own again. */
function tidy({ players, without, copies, counts }: Loose): SetupChanges {
  return {
    ...(players ? { players } : {}),
    ...(without && without.length > 0 ? { without } : {}),
    ...(copies && Object.keys(copies).length > 0 ? { copies } : {}),
    ...(counts && Object.keys(counts).length > 0 ? { counts } : {}),
  };
}

/** Brings a role back, or leaves it out. */
export function setRole(changes: SetupChanges, role: string, dealt: boolean): SetupChanges {
  const others = (changes.without ?? []).filter((r) => r !== role);
  if (dealt) return tidy({ ...changes, without: others });
  // A limit on a role that's gone would only be something else to read.
  const copies = dropped(changes.copies, role);
  return tidy({ ...changes, without: [...others, role].sort(), copies });
}

/** Sets the most copies of a role there can be. */
export function setCopies(
  changes: SetupChanges,
  dealing: Dealing,
  role: string,
  most: number,
): SetupChanges {
  const copies = dropped(changes.copies, role);
  const own = dealing.roles.find((r) => r.role === role)?.copies;
  return tidy({ ...changes, copies: most === own ? copies : { ...copies, [role]: most } });
}

/** Sets how many can play. */
export function setPlayers(
  changes: SetupChanges,
  dealing: Dealing,
  min: number,
  max: number,
): SetupChanges {
  const all = playerCounts(dealing);
  const whole = min === all[0] && max === all.at(-1);
  // Counts for a table that can't play now would be refused.
  const kept = Object.entries(changes.counts ?? {}).filter(
    ([players]) => min > max || (Number(players) >= min && Number(players) <= max),
  );
  const { without, copies } = changes;
  return tidy({
    without,
    copies,
    counts: Object.fromEntries(kept),
    players: whole ? undefined : { min, max },
  });
}

/** How many of each category are dealt to this many players, with the changes. */
export const countsFor = (changes: SetupChanges, dealing: Dealing, players: number) =>
  changes.counts?.[players] ?? dealing.counts[players] ?? {};

/** Sets how many of a category are dealt to this many players. */
export function setCount(
  changes: SetupChanges,
  dealing: Dealing,
  players: number,
  category: string,
  count: number,
): SetupChanges {
  const row = { ...countsFor(changes, dealing, players), [category]: count };
  const own = dealing.counts[players] ?? {};
  const same = Object.entries(row).every(([c, n]) => n === (own[c] ?? 0));
  const others = dropped(changes.counts, String(players));
  return tidy({ ...changes, counts: same ? others : { ...others, [players]: row } });
}
