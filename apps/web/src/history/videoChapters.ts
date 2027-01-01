/** Something to mark in a video: what it's called, and when it happened, in seconds since 1970. */
export interface Named {
  name: string;
  at: number;
}

/** The shortest a chapter can be, in seconds. Video sites ignore the list if one is shorter. */
const shortest = 10;

/**
 * The chapters of a video that began at a time, a line each. The first starts at nothing, as video sites need. It's
 * whatever was going on then, or `before` if the game hadn't begun.
 */
export function chaptersFrom(started: number, all: readonly Named[], before: string): string[] {
  const chapters: Named[] = [{ name: before, at: 0 }];
  for (const { name, at } of all) {
    const into = at - started;
    const last = chapters[chapters.length - 1];
    if (last && into - last.at < shortest) last.name = name;
    else chapters.push({ name, at: into });
  }
  const long = (chapters[chapters.length - 1]?.at ?? 0) >= 3600;
  return chapters.map(({ name, at }) => `${clock(at, long)} ${name}`);
}

function clock(seconds: number, long: boolean): string {
  const two = (part: number) => String(part).padStart(2, "0");
  const minutes = Math.floor(seconds / 60);
  const rest = two(seconds % 60);
  return long ? `${Math.floor(minutes / 60)}:${two(minutes % 60)}:${rest}` : `${minutes}:${rest}`;
}
