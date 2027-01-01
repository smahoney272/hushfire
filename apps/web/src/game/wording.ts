/**
 * The game's own words. The engine sends messages as keys and details; the sentences are in the
 * pack's Fluent text, then the standard library's, in the instance's language and then in English.
 * The rules for details are in crates/hushfire-engine/src/screen/text.rs.
 */
import { FluentBundle, FluentResource, type FluentVariable } from "@fluent/bundle";
import type { Detail, Name, SeatId, Text, Told } from "@hushfire/engine";
import { defaultGame } from "@hushfire/engine/games";
import { fetchedPack } from "./library";
import { packs, standard, type Translations } from "./texts";
import { placed } from "../i18n/direction";
import { listIn } from "../shared/formats";

/** The language every pack here is complete in (its `base-language`), and the last one tried. */
const english = "en";

/**
 * The languages to word a game in, most specific first: `pt-BR` tries `pt-BR`, then `pt`, then
 * English.
 */
function languagesFor(language: string): string[] {
  const parts = language.split("-");
  const tried = parts.map((_, at) => parts.slice(0, parts.length - at).join("-"));
  return [...new Set([...tried.filter((tag) => tag !== ""), english])];
}

/** The text these have in each language, as bundles: for each language, each text in turn. */
function bundles(texts: Translations[], language: string): FluentBundle[] {
  return languagesFor(language).flatMap((tag) =>
    texts.flatMap((text) => {
      const source = text[tag];
      if (source === undefined) return [];
      // `placed` keeps names in their place, where they need it. Fluent would mark every one.
      const bundle = new FluentBundle(tag, { useIsolating: false });
      bundle.addResource(new FluentResource(source));
      return [bundle];
    }),
  );
}

/** The words of a game this app has. */
const known = (game: string) => packs[game] ?? fetchedPack(game);

/** A game's pack, or the default game's for one this app doesn't have. */
const packFor = (game: string) => known(game) ?? packs[defaultGame];

/**
 * The games an instance that enables these offers, as the catalog decides: those it enables that
 * this app has, in its order, or the default if none.
 */
export function offeredGames(enabled: readonly string[]): string[] {
  const offered = [...new Set(enabled.filter((id) => known(id) !== undefined))];
  return offered.length > 0 ? offered : [defaultGame];
}

/** A game's name, from its pack, in a language such as `pt-BR` or else in English. */
export function gameTitle(game: string, language: string = english): string {
  const pack = known(game);
  return titleIn(pack?.text ?? {}, pack?.title ?? "", language) ?? game.replaceAll("-", " ");
}

/** A name from a pack's text, such as `pack-name`, for a pack that needn't be in use here. */
export function titleIn(text: Translations, message: string, language: string): string | undefined {
  for (const bundle of bundles([text], language)) {
    const pattern = bundle.getMessage(message)?.value;
    if (pattern) return bundle.formatPattern(pattern);
  }
  return undefined;
}

/** A game's words, for one language and one table. */
export interface Wording {
  /** Words a message. */
  say: (text: Text) => string;
  /** Words a name from the pack, such as the `role` called `seer`. */
  name: (kind: string, name: Name) => string;
  /** The help beside a name, such as what a role does. */
  help: (kind: string, name: Name) => string | undefined;
  /** Words something a seat was told, as that player would read it. */
  told: (seat: SeatId, told: Told) => string;
  /** What the Narrator gives a player at a real table for something they were told, such as a nod. */
  gesture: (seat: SeatId, told: Told) => string;
  /** Joins words as the instance's language does, such as "Ana, Ben and Cai". */
  list: (items: string[]) => string;
  /** A message with no details, or nothing if neither the pack nor the standard library has it. */
  optional: (key: string) => string | undefined;
}

/** Details worded for a sentence in one language. */
type Worded = (language: string) => Record<string, FluentVariable>;

/**
 * Words a game, such as `werewolf`, for a table whose seats have these names, in the instance's
 * language, such as `pt-BR`. What that language doesn't have is worded in English. `written` gives
 * the words someone wrote, by the identifier the game names them by, while they're still kept. `person` is who
 * `narrator-1` and `narrator-2` are, where two people play them.
 */
export function createWording(
  seatName: (seat: SeatId) => string,
  game: string = defaultGame,
  language: string = english,
  written: (id: string) => string | undefined = () => undefined,
  person: (narrator: Name) => string | undefined = () => undefined,
): Wording {
  const sources = bundles([packFor(game)?.text ?? {}, standard], language);
  const lists = new Map<string, Intl.ListFormat>();
  /** Joins a list as a sentence in this language does. */
  const join = (items: string[], tag: string) => {
    const format = lists.get(tag) ?? new Intl.ListFormat([tag, english], { type: "conjunction" });
    lists.set(tag, format);
    return format.format(items);
  };

  const find = (key: string, details: Worded = () => ({}), attribute?: string) => {
    for (const bundle of sources) {
      const message = bundle.getMessage(key);
      const pattern = attribute ? message?.attributes[attribute] : message?.value;
      // Problems with a message are for its tests to find. Here the best attempt is shown.
      if (pattern) return bundle.formatPattern(pattern, details(bundle.locales[0] ?? english), []);
    }
    return undefined;
  };

  /** "Narrator 1 (Bo)", where Bo is Narrator 1. */
  const withPerson = (value: Name, words: string) => {
    const who = person(value);
    return who === undefined ? words : `${words} (${who})`;
  };

  // A name the pack doesn't word under its own kind, such as a role named by a fact, is tried
  // as a role, a category and a team. The Rust checks in `screen::check` do the same.
  const name: Wording["name"] = (kind, value) => withPerson(value, nameAlone(kind, value));
  const nameAlone = (kind: string, value: Name) =>
    [kind, "role", "category", "team"]
      .map((as) => find(`${as}-${value}`))
      .find((found) => found !== undefined) ?? value.replaceAll("-", " ");

  /** Words a detail for a sentence in this language. */
  const word = (kind: string, detail: Detail, tag: string): FluentVariable => {
    if (detail === "nothing") return "";
    if ("yes-no" in detail) return detail["yes-no"] ? "yes" : "no";
    if ("number" in detail) return detail.number;
    if ("name" in detail) return placed(name(kind, detail.name), tag);
    if ("seat" in detail) return placed(seatName(detail.seat), tag);
    if ("free-text" in detail)
      return placed(written(detail["free-text"]) ?? find("text-gone") ?? "", tag);
    if ("list" in detail) {
      return join(
        detail.list.map((item) => String(word(kind, item, tag))),
        tag,
      );
    }
    if ("map" in detail) return record(detail.map, tag);
    return "";
  };

  /** A record, such as a row of the roster: its seat, then its names, as "Ana (Seer, The village)". */
  const record = (entries: Partial<Record<string, Detail>>, tag: string): string => {
    const { seat, ...rest } = entries;
    const said = Object.entries(rest)
      .filter((entry): entry is [string, Detail] => {
        const detail = entry[1];
        return detail !== undefined && detail !== "nothing" && !("yes-no" in detail);
      })
      .map(([kind, detail]) => String(word(kind, detail, tag)));
    const what = listIn(tag, said, "beside");
    if (seat === undefined) return what;
    const who = String(word("seat", seat, tag));
    return what === "" ? who : `${who} (${what})`;
  };

  /** Words a message, with more variables than its details if it needs them. */
  const sayWith = ({ key, fallback, details }: Text, more: Worded = () => ({})) => {
    const worded: Worded = (tag) => ({
      ...Object.fromEntries(
        Object.entries(details).map(([kind, detail]) => [kind, word(kind, detail, tag)]),
      ),
      ...more(tag),
    });
    return (
      find(key, worded) ??
      (fallback ? find(fallback, worded) : undefined) ??
      key.replaceAll("-", " ")
    );
  };
  const say: Wording["say"] = (text) => withPerson(text.key, sayWith(text));

  /** The details of something a seat was told, for its key and the fallback `-fact` key. */
  const toldText = (start: string, seat: SeatId, { about, fact, value }: Told): Text => {
    const own = about !== "game" && about.seat === seat;
    const begin = own ? `${start}-own` : start;
    return {
      key: `${begin}-${fact}`,
      fallback: `${begin}-fact`,
      details: {
        fact: { name: fact },
        [fact]: value,
        ...(about === "game" ? {} : { seat: about }),
      },
    };
  };

  return {
    say,
    name,
    help: (kind, value) => find(`${kind}-${value}`, undefined, "help"),
    told: (seat, told) => say(toldText("told", seat, told)),
    gesture: (seat, told) => {
      // A name as the pack spells it, for a gesture to choose by.
      const { fact, value } = told;
      const plain = (tag: string) =>
        value !== "nothing" && "name" in value ? value.name : word(fact, value, tag);
      return sayWith(toldText("gesture", seat, told), (tag) => ({ value: plain(tag) }));
    },
    list: (items) => join(items, language),
    optional: (key) => find(key),
  };
}
