/** Changing a pack's setup before a game (docs/adr/0102-setups-of-your-own.md). */
import type { Name } from "./generated/screen";

/** What's changed of a setup. Anything left out is as the pack has it. */
export interface SetupChanges {
  /** How many can play, if that's fewer tables than the setup is for. */
  players?: { min: number; max: number };
  /** The setup's roles that are never dealt. */
  without?: Name[];
  /** The most copies of a role there can be. */
  copies?: Record<Name, number>;
  /** How many of each category are dealt, by the number of players. Each one here is given whole. */
  counts?: Record<string, Record<Name, number>>;
}

/** A setup as its pack has it, for someone to change. */
export interface Dealing {
  /** Its roles, in its order, with the category each is counted in and the most copies of it. */
  roles: { role: Name; category: Name; copies: number }[];
  /** How many of each category are dealt, by the number of players. */
  counts: Record<string, Record<Name, number>>;
}

/** Why a setup can't be played with some changes. */
export type ChangeProblem =
  /** The setup has no such role. */
  | { "unknown-role": Name }
  /** Every game of the setup has this role. */
  | { required: Name }
  /** A role that's still there is only dealt beside one that isn't. */
  | { needs: { role: Name; needs: Name } }
  /** A role is dealt, but no copies of it are allowed. */
  | { "no-copies": Name }
  /** The setup isn't for these numbers of players. */
  | { players: { least: number; most: number } }
  | { "unknown-count": number }
  | { "unknown-category": { players: number; category: Name } }
  /** The counts for this many players add up to another number. */
  | { total: { players: number; total: number } }
  /** The setup always deals somebody in this category, and these counts deal nobody. */
  | { nobody: { players: number; category: Name } }
  /** There aren't enough roles and copies of them to deal to this many players. */
  | { "too-few": number };
