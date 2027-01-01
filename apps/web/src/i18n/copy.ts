/**
 * An instance's own words for a few parts of the app (instances.md section 4). They're in a Fluent
 * file for each language, beside the instance file, which names them in `[copy]`. The build reads
 * them, and stops if they break a rule. The server checks the same rules in
 * `crates/hushfire-server/src/config/copy.rs`, and shared fixtures keep the two alike.
 */
import { FluentResource } from "@fluent/bundle";

/** A message's text as the parser gives it. */
type Pattern = FluentResource["body"][number]["value"];

/** The app's messages an instance has worded itself, by key, for each language. */
export type Copy = Readonly<Record<string, Readonly<Record<string, string>>>>;

/** What reading a file gives: its messages by the app's keys, or every problem found. */
export type CopyResult =
  { ok: true; messages: Record<string, string> } | { ok: false; errors: string[] };

/** The messages an instance can word itself: the app's key, and the most characters it can have. */
const messages: Readonly<Record<string, { key: string; most: number }>> = {
  "welcome-label": { key: "home.eyebrow", most: 60 },
  "welcome-heading": { key: "home.heading", most: 60 },
  "welcome-text": { key: "home.lead", most: 300 },
  narrator: { key: "words.narrator", most: 24 },
  space: { key: "words.space", most: 24 },
  group: { key: "words.group", most: 24 },
};

/** The messages that are only what something is called, with a `.plural` for two or more. */
const names = ["narrator", "space", "group"];

/** What a message can put in, as the app's own messages name it. */
const variables: Readonly<Record<string, string>> = {
  instance: "{{instance}}",
  narrator: "{{narratorWord}}",
};

/** Names that belong to the instance's team, as the server's name check has them. */
const team = /^(admin|administrator|mod|moderator|operator|staff)[sz]?$/i;

/** Reads one language's file. */
export function parseCopy(source: string): CopyResult {
  const errors: string[] = [];
  const found: Record<string, string> = {};
  const text = source.replace(/\r\n/g, "\n");
  const read = new Map(new FluentResource(text).body.map((entry) => [entry.id, entry]));

  /** A message's words on one line. */
  const words = (pattern: Pattern | undefined, id: string, most: number) => {
    let shown = "";
    let message = "";
    for (const part of typeof pattern === "string" ? [pattern] : (pattern ?? [])) {
      if (typeof part === "string") {
        shown += part;
        message += part;
      } else if (names.some((name) => id === name || id === `${name}.plural`))
        errors.push(`${id} must be plain words`);
      else if (part.type === "var" && Object.hasOwn(variables, part.name)) {
        message += variables[part.name] ?? "";
      } else errors.push(`${id} can put in only { $instance } and { $narrator }`);
    }
    shown = shown.replace(/\s+/g, " ").trim();
    if (shown === "") errors.push(`${id} has no words`);
    if (/\p{Cc}/u.test(shown)) errors.push(`${id} has a character that can't be shown`);
    if (Array.from(shown).length > most) errors.push(`${id} must be ${most} characters or fewer`);
    return message.replace(/\s+/g, " ").trim();
  };

  // The parser skips what it can't read, so each line that starts something is looked for.
  const seen = new Set<string>();
  for (const [at, line] of text.split("\n").entries()) {
    if (line.trim() === "" || /^#{1,3}( |$)/.test(line) || /^[ }]/.test(line)) continue;
    const id = /^(-?[A-Za-z][\w-]*) *=/.exec(line)?.[1];
    if (id === undefined) {
      errors.push(`line ${at + 1} isn't Fluent text`);
      continue;
    }
    const known = Object.hasOwn(messages, id) ? messages[id] : undefined;
    if (!known) {
      errors.push(`${id} can't be changed; instances may set ${Object.keys(messages).join(", ")}`);
      continue;
    }
    if (seen.has(id)) errors.push(`${id} is there twice`);
    seen.add(id);
    const entry = read.get(id);
    if (!entry) {
      errors.push(`line ${at + 1} isn't Fluent text`);
      continue;
    }
    const value = words(entry.value, id, known.most);
    found[known.key] = value;
    const attributes = Object.keys(entry.attributes);
    if (names.includes(id)) {
      if (attributes.join() === "plural") {
        const plural = words(entry.attributes.plural, `${id}.plural`, known.most);
        found[`${known.key}s`] = plural;
        const said = `${value} ${plural}`.split(/[^\p{L}\p{N}]+/u);
        if (id === "narrator" && said.some((word) => team.test(word))) {
          errors.push("narrator can't be what the instance's own team is called");
        }
      } else errors.push(`${id} needs a .plural, and nothing else`);
    } else if (attributes.length > 0) errors.push(`${id}.${attributes[0]} can't be changed`);
  }
  return errors.length > 0 ? { ok: false, errors } : { ok: true, messages: found };
}

/** Reads every file the instance file names, with `read` for a file beside it. */
export function readCopy(files: Record<string, string>, read: (file: string) => string): Copy {
  return Object.fromEntries(
    Object.entries(files).map(([language, file]) => {
      const result = parseCopy(read(file));
      if (!result.ok) throw new Error(`Invalid ${file}:\n  ${result.errors.join("\n  ")}`);
      return [language, result.messages];
    }),
  );
}
