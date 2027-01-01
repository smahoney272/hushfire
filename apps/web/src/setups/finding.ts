import { factsOf } from "../game/library";
import type { PublishedSetup } from "./generated/protocol";

/** Whom a game can be suitable for, the youngest first. */
export const ratings = ["everyone", "teen", "adult"] as const;
export type Rating = (typeof ratings)[number];

/** What published setups can be put in order by. */
export const orders = ["newest", "liked", "played", "simplest", "name"] as const;
export type Order = (typeof orders)[number];

/** What someone's looking for among them. */
export interface Finding {
  words: string;
  /** A game's id, or nothing for any. */
  game: string;
  /** How many will play, as it's typed. */
  players: string;
  /** Whom it has to be suitable for, or nothing for any. */
  suits: Rating | "";
  order: Order;
}
export const anything: Finding = { words: "", game: "", players: "", suits: "", order: "newest" };

/** How much a setup's roles ask of people, by how many of them ask more than the rest. */
export type Asks = "little" | "some" | "much";
export function asks({ roles, complex }: Pick<PublishedSetup, "roles" | "complex">): Asks {
  if (complex === 0) return "little";
  return complex * 3 <= roles ? "some" : "much";
}

const share = ({ roles, complex }: PublishedSetup) => (roles === 0 ? 0 : complex / roles);

/** Those that fit, in the order that's wanted. */
export function found(
  all: readonly PublishedSetup[],
  { words, game, players, suits, order }: Finding,
  called: (one: PublishedSetup) => string,
  language: string,
): PublishedSetup[] {
  const wanted = words.trim().toLocaleLowerCase(language);
  const many = Number.parseInt(players, 10);
  const old = (rating: Rating | "") => ratings.findIndex((one) => one === rating);
  // One whose game this app doesn't have can't be said to suit anyone.
  const suited = (one: PublishedSetup) => {
    const rating = factsOf(one.setup.game)?.rating;
    return suits === "" || (rating !== undefined && old(rating) <= old(suits));
  };
  const fits = (one: PublishedSetup) =>
    suited(one) &&
    (game === "" || one.setup.game === game) &&
    called(one).toLocaleLowerCase(language).includes(wanted) &&
    (Number.isNaN(many) ||
      (one.players !== null && many >= one.players.least && many <= one.players.most));
  const byName = (a: PublishedSetup, b: PublishedSetup) =>
    called(a).localeCompare(called(b), language);
  const orderly = {
    newest: (a: PublishedSetup, b: PublishedSetup) => b.at - a.at,
    liked: (a: PublishedSetup, b: PublishedSetup) => b.likes - a.likes || b.plays - a.plays,
    played: (a: PublishedSetup, b: PublishedSetup) => b.plays - a.plays || b.likes - a.likes,
    name: byName,
    simplest: (a: PublishedSetup, b: PublishedSetup) => share(a) - share(b),
  }[order];
  return all.filter(fits).sort((a, b) => orderly(a, b) || byName(a, b));
}
