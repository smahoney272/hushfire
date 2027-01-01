/**
 * A little French for the game's words, to show they follow the instance's language. Tests add it
 * with `vi.mock("…/game/texts", …)`. Only Folk Werewolf and a few standard messages have it, so
 * everything else shows how wording falls back to English.
 */
import type * as Texts from "../game/texts";

/** Folk Werewolf's French: its name and one role. */
const werewolf = `pack-name = Loup-garou du village
role-seer = Voyante
`;

/** The standard library's French: two messages, one of them counted. */
const standard = `announced-role = { $seat } avait le rôle : { $role }.
woken-together = Tu te réveilles avec ton groupe : { $with }.
votes-left = { $votes ->
    [one] { $votes } vote restant
   *[other] { $votes } votes restants
}
`;

/** The bundled texts, with the French above added. */
export function withFrench(texts: typeof Texts): typeof Texts {
  const packs = Object.fromEntries(
    Object.entries(texts.packs).map(([id, pack]) => [
      id,
      id === "werewolf" ? { ...pack, text: { ...pack.text, fr: werewolf } } : pack,
    ]),
  );
  return { ...texts, packs, standard: { ...texts.standard, fr: standard } };
}
