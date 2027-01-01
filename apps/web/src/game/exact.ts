import type { Exact, ExactLine, Said } from "@hushfire/engine/board";
import type { TFunction } from "i18next";
import type { Wording } from "./wording";
import type en from "../i18n/locales/en.json";
import { listIn } from "../shared/formats";

/** A sentence's key, without the endings for one and for several. */
type Key<K> = K extends `${infer Stem}_${"one" | "other"}` ? Stem : K;

/** Words the exact rules of a game's abilities (docs/adr/0101-exact-rules-text.md). */
export function wordExact(t: TFunction, wording: Wording, language: string) {
  const word = (said: Said): string => {
    if ("number" in said) return String(said.number);
    if ("name" in said) return wording.name(...said.name);
    if ("letter" in said) return letter(said.letter);
    if ("and" in said) return wording.list(said.and.map(within));
    if ("or" in said) return listIn(language, said.or.map(within), "or");
    const [key, gaps] = said.say;
    const words: Record<string, string | number> = {};
    for (const [gap, held] of Object.entries(gaps)) {
      // A plain number stays one, so the sentence can agree with it.
      const whole = key === "not" ? within : word;
      words[gap] = "number" in held ? held.number : whole(held);
    }
    return t(`exact.${key as Key<keyof (typeof en)["exact"]>}`, words);
  };
  /** Words for part of something longer, with brackets where "and" and "or" could be read two ways. */
  const within = (said: Said) => ("and" in said || "or" in said ? `(${word(said)})` : word(said));
  /** A whole line. Its first word may have come from a gap. */
  return (said: Said) => {
    const line = word(said);
    const first = /\p{L}/u.exec(line)?.index ?? 0;
    return first > 1
      ? line
      : line.slice(0, first) +
          line.charAt(first).toLocaleUpperCase(language) +
          line.slice(first + 1);
  };
}

/** The words with a meaning of their own, and the sentences that use each. */
const terms = {
  may: ["pick-may"],
  must: ["pick-must", "act-must", "truth-auto"],
  might: ["truth-may-be-false", "truth-arbitrary", "truth-random"],
  attack: ["kill", "kill-bypass"],
  marker: ["mark", "mark-value", "unmark", "has", "has-at-least", "marks", "marks-of"],
  visiting: ["pick-visit"],
  working: ["truth-auto", "truth-may-be-false", "malf-run", "malf-narrator"],
  real: ["real", "really", "reveal-true"],
} satisfies Record<string, (keyof (typeof en)["exact"] | Key<keyof (typeof en)["exact"]>)[]>;

export type Term = keyof typeof terms;

/** Every sentence some lines use. */
function sentences(lines: readonly ExactLine[], used = new Set<string>()): Set<string> {
  const from = (said: Said) => {
    if ("say" in said) {
      used.add(said.say[0]);
      Object.values(said.say[1]).forEach(from);
    } else if ("and" in said) said.and.forEach(from);
    else if ("or" in said) said.or.forEach(from);
  };
  for (const { said, under } of lines) {
    from(said);
    sentences(under ?? [], used);
  }
  return used;
}

/** The words in some abilities' rules that need their meaning given, in the glossary's order. */
export function termsIn(abilities: readonly Exact[]): Term[] {
  const used = sentences(abilities.flatMap(({ lines }) => lines));
  return (Object.keys(terms) as Term[]).filter((term) => terms[term].some((key) => used.has(key)));
}

/** A, B, C and on to Z, and then A2. */
function letter(at: number): string {
  const round = Math.floor(at / 26);
  return String.fromCharCode(65 + (at % 26)) + (round > 0 ? String(round + 1) : "");
}
