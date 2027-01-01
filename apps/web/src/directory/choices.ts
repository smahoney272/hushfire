import type { Reason, Wanted, When } from "./generated/protocol";
import { startOf } from "./months";

export const whens: readonly When[] = ["soon", "today", "tomorrow", "week", "weekend"];

/** What someone chose to see. A month on the calendar isn't part of it. */
export type Choices = Omit<Wanted, "from" | "until">;

/** Every game. */
export const anything: Choices = {
  words: "",
  free: false,
  in_person: null,
  costs: null,
  when: null,
  game: null,
  minutes: null,
  narrated: null,
  talking: null,
  experience: null,
  taking: null,
  language: null,
  comforts: [],
  audience: null,
};

/** Whether these leave any games out. */
export const chosen = (choices: Choices): boolean =>
  JSON.stringify(choices) !== JSON.stringify(anything);

/** What to ask the server for, and only in one month if they're looking at that. */
export function wantedIn(choices: Choices, month?: string): Wanted {
  const at = (later: number) =>
    month === undefined ? null : startOf(month, later).getTime() / 1000;
  return { ...choices, from: at(0), until: at(1) };
}

/** How far ahead of UTC this device's clock is, in minutes. */
export const utcOffset = (): number => 0 - new Date().getTimezoneOffset();

/** What to say of why a listing is where it is, in order. */
export const reasonsFor = (why: readonly Reason[], choices: Choices): ("asked" | Reason)[] => [
  ...(chosen(choices) ? (["asked"] as const) : []),
  ...why,
];

declare module "@tanstack/react-router" {
  interface HistoryState {
    /** The games someone chose to see. It stays on their device, and out of the address. */
    games?: Choices;
  }
}
