import { createContext } from "react";

/**
 * Who each of the two Narrators is, in a game where players choose which to ask (ADR 0184): their names by
 * `narrator-1` and `narrator-2`. Empty while one person plays both.
 */
export type TwoNarrators = Partial<Record<string, string>>;

export const NarratorsByName = createContext<TwoNarrators>({});
/** Which of them this person is, if either. */
export const YouNarrate = createContext<string | undefined>(undefined);
