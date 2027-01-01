import { calendarFile } from "../shared/calendar";
import type { ListingView } from "./generated/protocol";

interface CalendarOf {
  listings: readonly ListingView[];
  /** The instance's name. */
  name: string;
  /** Where the app is, such as `https://example.org`. */
  origin: string;
  /** In seconds since 1970. */
  now: number;
  /** How many minutes before each game to remind them, if they want that. */
  reminds?: number | undefined;
}

/** Games as a calendar file, which calendar apps can open. */
export function calendarOf({ listings, ...file }: CalendarOf): string {
  const events = listings.map(({ id, starts_at, says, space, address }) => {
    const page = `${file.origin}/games/${id}`;
    return {
      id,
      starts: starts_at,
      ends: starts_at + says.minutes * 60,
      title: says.title,
      at: says.area === undefined ? undefined : [address, says.area].filter(Boolean).join(", "),
      about: [space, says.about, page].filter(Boolean).join("\n\n"),
      page,
    };
  });
  return calendarFile({ ...file, events, kind: "Games" });
}
