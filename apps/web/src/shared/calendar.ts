/** The longest a line can be, in bytes (RFC 5545 section 3.1). */
const LONGEST = 75;

/** Text as a calendar file has it. */
const text = (value: string) =>
  value
    .replace(/\\/g, "\\\\")
    .replace(/([;,])/g, "\\$1")
    .replace(/\r\n|\r|\n/g, "\\n");

/** A time as one has it, by UTC. */
const time = (seconds: number) => new Date(seconds * 1000).toISOString().replace(/[-:]|\.\d+/g, "");

/** A line, carried on with a space at the start of the next where it's too long. No character is cut in two. */
function folded(line: string): string {
  const bytes = (part: string) => new TextEncoder().encode(part).length;
  let [whole, size] = ["", 0];
  for (const character of line) {
    const more = bytes(character);
    if (size + more > LONGEST) {
      whole += "\r\n ";
      size = 1;
    }
    whole += character;
    size += more;
  }
  return whole;
}

/** Something with a time, in seconds since 1970. */
export interface CalendarEvent {
  id: string;
  starts: number;
  ends: number;
  title: string;
  /** Where it is, if that's somewhere. */
  at?: string | undefined;
  about: string;
  /** Its page in the app. */
  page: string;
}

interface CalendarFile {
  events: readonly CalendarEvent[];
  /** What kind of thing they are, such as `Games`, for the apps that read it. */
  kind: string;
  /** The instance's name. */
  name: string;
  /** Where the app is, such as `https://example.org`. */
  origin: string;
  /** In seconds since 1970. */
  now: number;
  /** How many minutes before each to remind them, if they want that. */
  reminds?: number | undefined;
}

/** A calendar file (RFC 5545), which calendar apps can open. */
export function calendarFile({ events, kind, name, origin, now, reminds }: CalendarFile): string {
  const lines = events.flatMap(({ id, starts, ends, title, at, about, page }) => [
    "BEGIN:VEVENT",
    `UID:${id}@${new URL(origin).hostname}`,
    `DTSTAMP:${time(now)}`,
    `DTSTART:${time(starts)}`,
    `DTEND:${time(ends)}`,
    `SUMMARY:${text(title)}`,
    ...(at === undefined ? [] : [`LOCATION:${text(at)}`]),
    `DESCRIPTION:${text(about)}`,
    `URL:${page}`,
    ...(reminds === undefined
      ? []
      : [
          "BEGIN:VALARM",
          "ACTION:DISPLAY",
          `DESCRIPTION:${text(title)}`,
          `TRIGGER:-PT${reminds}M`,
          "END:VALARM",
        ]),
    "END:VEVENT",
  ]);
  return [
    "BEGIN:VCALENDAR",
    "VERSION:2.0",
    `PRODID:-//${text(name)}//${kind}//EN`,
    ...lines,
    "END:VCALENDAR",
    "",
  ]
    .map(folded)
    .join("\r\n");
}
