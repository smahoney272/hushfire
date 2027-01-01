/**
 * The game's text as this app bundles it: each pack's Fluent files and the standard library's, in
 * every language they're written in. A file's name is its language, as in `i18n/pt-BR.ftl`.
 */
import { builtInGames } from "@hushfire/engine/games";

/** Fluent text by language tag, such as `en` or `pt-BR`. */
export type Translations = Readonly<Partial<Record<string, string>>>;

/** The language a file is in, from its name. */
const languageOf = (path: string) => path.replace(/^.*\/|\.ftl$/g, "");

/** Files found by `import.meta.glob`, keyed by path, as translations keyed by language. */
function byLanguage(files: Record<string, string>): Translations {
  return Object.fromEntries(Object.entries(files).map(([path, text]) => [languageOf(path), text]));
}

/** A game this app can word. */
export interface Pack {
  /** The pack's text. */
  text: Translations;
  /** The message that names the game. */
  title: string;
}

/** Every built-in pack's text, by the pack's id, which is also the name of its folder. */
const packTexts = new Map<string, Record<string, string>>();
for (const [path, text] of Object.entries(
  import.meta.glob<string>("../../../../content/{official,conformance}/*/i18n/*.ftl", {
    query: "?raw",
    import: "default",
    eager: true,
  }),
)) {
  const id = path.split("/").at(-3) ?? "";
  packTexts.set(id, { ...packTexts.get(id), [languageOf(path)]: text });
}

/** The games this app can word, by their ids: every game of the packs that come with it. */
export const packs: Readonly<Record<string, Pack>> = Object.fromEntries(
  builtInGames.map(({ id, pack, title }) => [id, { text: packTexts.get(pack) ?? {}, title }]),
);

/** The standard library's text, which every game falls back on after its pack's. */
export const standard: Translations = byLanguage(
  import.meta.glob<string>("../../../../crates/hushfire-stdlib/i18n/*.ftl", {
    query: "?raw",
    import: "default",
    eager: true,
  }),
);
