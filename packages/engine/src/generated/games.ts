// Generated from the Rust types by crates/hushfire-games/examples/typescript.rs. Don't edit.
/** Whether a game takes a Narrator: it needs one, can be run by the rules instead, or always is. */
export type NarratorUse = "needed" | "optional" | "never";

/** A game: its id, its pack, and the message in the pack that names it. */
export interface BuiltInGame {
  readonly id: string;
  readonly pack: string;
  readonly title: string;
  readonly narrator: NarratorUse;
  /** The modifiers a game can be started with, each named by the pack's `modifier-<id>` message. */
  readonly modifiers: readonly GameModifier[];
  /** The states a player can be in, each named by a `state-<id>` message. */
  readonly states: readonly string[];
  /** The teams it deals, each named by the pack's `team-<id>` message. */
  readonly teams: readonly string[];
  /** Whether it has roles that ask more of whoever plays them. */
  readonly complex: boolean;
  /** How its table is laid out. */
  readonly table: TableShape;
  /** Who it's suitable for. */
  readonly rating: Rating;
  /** What it contains that people may want to know about before they play. */
  readonly contains: readonly ContentTag[];
}

/** Who a pack is suitable for. */
export type Rating = "everyone" | "teen" | "adult";

/** Something a pack contains that people may want to know about before they play. */
export type ContentTag =
  | "death"
  | "violence"
  | "horror"
  | "alcohol-and-drugs"
  | "strong-language"
  | "romance"
  | "religion";

/** How a table is laid out on screen. */
export type TableShape = "circle" | "row" | "cards" | "sides";

/** A rule change for a whole game, and the ones it can't be played with. */
export interface GameModifier {
  readonly id: string;
  readonly excludes: readonly string[];
}

/** The games of a pack that doesn't come with the app, and its Fluent text by language. */
export interface PackWords {
  /** The picture of each role that has one, by its name in the pack's `art/`. */
  readonly pictures?: Readonly<Partial<Record<string, string>>>;
  readonly games: readonly BuiltInGame[];
  readonly text: Readonly<Partial<Record<string, string>>>;
}

/** The game played where nothing else is chosen. */
export const defaultGame = "werewolf";

/** Every game of the packs that come with the app, by id. */
export const builtInGames: readonly BuiltInGame[] = [
  {"id":"borrowed-coats-cloakroom","pack":"borrowed-coats","title":"setup-cloakroom","narrator":"optional","modifiers":[],"states":["silenced","voteless"],"teams":["house","ring","stowaways"],"complex":false,"table":"circle","rating":"everyone","contains":[]},
  {"id":"gaslight-row-long-fog","pack":"gaslight-row","title":"setup-long-fog","narrator":"optional","modifiers":[],"states":["deafened"],"teams":["row","syndicate","chapel","fire","farce"],"complex":false,"table":"circle","rating":"teen","contains":["death"]},
  {"id":"guild-hall-council","pack":"guild-hall","title":"setup-council","narrator":"optional","modifiers":[],"states":["silenced","voteless"],"teams":["guilds","ring"],"complex":false,"table":"circle","rating":"everyone","contains":[]},
  {"id":"locked-box-attic","pack":"locked-box","title":"setup-attic","narrator":"optional","modifiers":[],"states":["silenced","voteless"],"teams":["guessers","confidants"],"complex":false,"table":"circle","rating":"everyone","contains":[]},
  {"id":"long-night","pack":"fenlight","title":"setup-long-night","narrator":"needed","modifiers":[],"states":["silenced","voteless"],"teams":["lantern","mire"],"complex":false,"table":"circle","rating":"everyone","contains":["death"]},
  {"id":"low-tide","pack":"fenlight","title":"setup-low-tide","narrator":"needed","modifiers":[],"states":["silenced","voteless"],"teams":["lantern","mire"],"complex":false,"table":"circle","rating":"everyone","contains":["death"]},
  {"id":"mafia-big-city","pack":"mafia","title":"setup-big-city","narrator":"optional","modifiers":[{"id":"secret-ballots","excludes":[]},{"id":"steady-nights","excludes":[]},{"id":"teams-only","excludes":[]}],"states":["silenced","voteless"],"teams":["town","mafia"],"complex":true,"table":"circle","rating":"everyone","contains":["death"]},
  {"id":"mafia-small-town","pack":"mafia","title":"setup-small-town","narrator":"optional","modifiers":[{"id":"secret-ballots","excludes":[]},{"id":"steady-nights","excludes":[]},{"id":"teams-only","excludes":[]}],"states":["silenced","voteless"],"teams":["town","mafia"],"complex":true,"table":"circle","rating":"everyone","contains":["death"]},
  {"id":"mistfall","pack":"fenlight","title":"setup-mistfall","narrator":"needed","modifiers":[],"states":["silenced","voteless"],"teams":["lantern","mire"],"complex":false,"table":"circle","rating":"everyone","contains":["death"]},
  {"id":"moonlit-ball-midnight","pack":"moonlit-ball","title":"setup-midnight","narrator":"optional","modifiers":[],"states":["silenced","voteless"],"teams":["dancers"],"complex":false,"table":"circle","rating":"everyone","contains":[]},
  {"id":"parted-decks-night-ferry","pack":"parted-decks","title":"setup-night-ferry","narrator":"optional","modifiers":[],"states":["silenced","voteless"],"teams":["harbour","gale"],"complex":false,"table":"circle","rating":"everyone","contains":[]},
  {"id":"salt-road-crossing","pack":"salt-road","title":"setup-crossing","narrator":"optional","modifiers":[],"states":["silenced","voteless"],"teams":["caravan","raiders"],"complex":false,"table":"circle","rating":"everyone","contains":[]},
  {"id":"silent-supper-three-courses","pack":"silent-supper","title":"setup-three-courses","narrator":"optional","modifiers":[],"states":["silenced","voteless"],"teams":["diners","meddlers"],"complex":false,"table":"circle","rating":"everyone","contains":[]},
  {"id":"velvet-court-soiree","pack":"velvet-court","title":"setup-soiree","narrator":"optional","modifiers":[],"states":["silenced","voteless"],"teams":["guests"],"complex":false,"table":"circle","rating":"everyone","contains":[]},
  {"id":"werewolf","pack":"werewolf","title":"pack-name","narrator":"optional","modifiers":[{"id":"clear-majority","excludes":[]},{"id":"secret-ballots","excludes":[]},{"id":"steady-nights","excludes":[]},{"id":"teams-only","excludes":[]}],"states":["silenced","voteless"],"teams":["village","werewolves"],"complex":true,"table":"circle","rating":"everyone","contains":["death"]},
  {"id":"werewolf-wise-woman","pack":"werewolf","title":"setup-wise-woman","narrator":"needed","modifiers":[{"id":"clear-majority","excludes":[]},{"id":"secret-ballots","excludes":[]},{"id":"steady-nights","excludes":[]},{"id":"teams-only","excludes":[]}],"states":["silenced","voteless"],"teams":["village","werewolves"],"complex":true,"table":"circle","rating":"everyone","contains":["death"]},
  {"id":"winter-station-long-dark","pack":"winter-station","title":"setup-long-dark","narrator":"optional","modifiers":[],"states":["silenced","voteless"],"teams":["crew","hollow"],"complex":false,"table":"circle","rating":"teen","contains":["horror"]},
  {"id":"wrong-postcard-letters","pack":"wrong-postcard","title":"setup-letters","narrator":"optional","modifiers":[],"states":["silenced","voteless"],"teams":["friends","strangers"],"complex":false,"table":"circle","rating":"everyone","contains":[]},
];
