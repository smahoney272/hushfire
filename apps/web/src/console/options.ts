import type { SafetySettings, Tightening } from "./generated/protocol";

/** The settings with a short list of answers. The rest have fields of their own. */
export type ListedSetting = Exclude<keyof SafetySettings, "audiences" | "voice_wait">;

/** What each can be, from the loosest to the strictest. */
export const options: { [K in ListedSetting]: readonly SafetySettings[K][] } = {
  minimum_age: [13, 16, 18],
  names: ["standard", "strict"],
  photos: ["everywhere", "adults-only-places", "off"],
  minors_and_adults: ["allowed", "off"],
  minors_and_strangers: ["allowed", "off"],
  protective_hold: ["off", "on"],
  minors_suggested: ["allowed", "off"],
  minor_profiles: ["everyone", "members"],
  minor_histories: ["allowed", "off"],
  minor_links: ["allowed", "off"],
  minor_paid: ["allowed", "off"],
  minors_broadcast: ["allowed", "off"],
  direct_messages: ["everyone", "members", "friends", "off"],
  friend_requests: ["everyone", "members", "off"],
  private_voice: ["everyone", "not-across-ages", "off"],
  video: ["everywhere", "adults-only-rooms", "off"],
  teens_only_staff: ["any-adult", "vetted", "vetted-team"],
};

/** Who rooms and spaces can be for. The server refuses teenagers only until the checklist is done. */
export const audiences = ["mixed", "adults-only", "teens-only"] as const;

/** The longest wait the server keeps, in hours. */
export const longestWait = 65535;

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** The settings that aren't as they were. */
export const changed = (from: SafetySettings, to: SafetySettings) =>
  (Object.keys(from) as (keyof SafetySettings)[]).filter((name) => !same(from[name], to[name]));

/** The settings that can be stricter for one country's people: those about a person, not a place. */
export const byCountry = [
  "minimum_age",
  "minors_and_adults",
  "minors_and_strangers",
  "minors_suggested",
  "minor_profiles",
  "minor_histories",
  "minors_broadcast",
  "direct_messages",
  "friend_requests",
  "private_voice",
  "voice_wait",
  "video",
] as const satisfies readonly (keyof SafetySettings)[];
export type CountrySetting = (typeof byCountry)[number];

/** What's stricter in `there` than for everyone else, which is all a country keeps. */
export function stricterIn(everyone: SafetySettings, there: SafetySettings): Tightening {
  const wanted = { ...there, voice_wait: Math.max(everyone.voice_wait, there.voice_wait) };
  const differs = byCountry.filter((name) => wanted[name] !== everyone[name]);
  return Object.fromEntries(differs.map((name) => [name, wanted[name]]));
}
