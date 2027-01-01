/** Who can be mentioned in a room's chat. No two people in a room have the same name. */
export interface Mentionable {
  /** Everyone whose name this person can see. */
  names: string[];
  /** What this person is called, if they're in the room by name. */
  you: string | undefined;
}

/** A piece of what someone wrote: some words, or someone's name after an `@`. */
export interface Piece {
  text: string;
  mentions?: string;
}

/** Whoever this device knows is in the room, from what each part of the screen shows. */
export function whoIsHere(
  {
    lobby,
    narrators,
    waiting = [],
  }: {
    lobby?: { you: number; narrator: Named; players: Named[] } | undefined;
    narrators?: { you: number; people: Named[] } | undefined;
    waiting?: Named[] | undefined;
  },
  seated: string[],
  seat: number | undefined,
): Mentionable {
  const run = narrators?.people ?? (lobby ? [lobby.narrator] : []);
  const people = [...run, ...(lobby?.players ?? []), ...waiting];
  const you = lobby?.you ?? narrators?.you;
  // Seat numbers can have gaps, which this leaves out.
  const names = new Set([...people.map(({ name }) => name), ...Object.values(seated)]);
  return {
    names: [...names],
    you: (seat === undefined ? undefined : seated[seat]) ?? people.find((p) => p.id === you)?.name,
  };
}

interface Named {
  id: number;
  name: string;
}

const ofWord = /[\p{L}\p{N}_]/u;
const same = (one: string, other: string) => one.toLowerCase() === other.toLowerCase();

/** Whoever is mentioned at a place in the words, if anyone is. */
function mentionedAt(words: string, at: number, names: string[]): string | undefined {
  // An `@` inside a word is something else, such as an email address.
  if (words[at] !== "@" || ofWord.test(words[at - 1] ?? "")) return undefined;
  const found = names.filter((name) => {
    const end = at + 1 + name.length;
    return same(words.slice(at + 1, end), name) && !ofWord.test(words[end] ?? "");
  });
  // "Ana Maria" and not "Ana", where both are here.
  return found.sort((a, b) => b.length - a.length)[0];
}

/** What someone wrote, cut where people are mentioned. */
export function cutMentions(words: string, names: string[]): Piece[] {
  const pieces: Piece[] = [];
  let from = 0;
  for (let at = words.indexOf("@"); at >= 0; at = words.indexOf("@", at + 1)) {
    const name = mentionedAt(words, at, names);
    if (name === undefined) continue;
    if (at > from) pieces.push({ text: words.slice(from, at) });
    from = at + 1 + name.length;
    pieces.push({ text: words.slice(at, from), mentions: name });
  }
  if (from < words.length) pieces.push({ text: words.slice(from) });
  return pieces;
}

/** Whether what someone wrote mentions this person. */
export const isMentioned = (words: string, { names, you }: Mentionable) =>
  you !== undefined && cutMentions(words, names).some(({ mentions }) => mentions === you);

/** The most names offered at once. */
const MOST = 6;

/** The name someone is part-way through after an `@`, where it starts, and who it could be. */
export function mentioning(
  draft: string,
  caret: number,
  { names, you }: Mentionable,
): { from: number; names: string[] } | undefined {
  const from = draft.lastIndexOf("@", caret - 1);
  if (from < 0 || caret <= from || ofWord.test(draft[from - 1] ?? "")) return undefined;
  const typed = draft.slice(from + 1, caret);
  const could = names.filter(
    (name) => name !== you && same(name.slice(0, typed.length), typed) && name !== typed,
  );
  return could.length > 0 ? { from, names: could.slice(0, MOST) } : undefined;
}
