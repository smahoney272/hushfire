// Generated from the Rust types by crates/hushfire-server/examples/typescript.rs. Don't edit.

/**
 * A game roles can be added to.
 */
export type Base = { 
/**
 * The game's id, such as `mafia-big-city`.
 */
game: string, 
/**
 * Its teams, for new roles to play for.
 */
teams: Array<string>, };

/**
 * How someone dies.
 */
export type How = "any" | "voted-out" | "killed";

/**
 * A new role.
 */
export type NewRole = { 
/**
 * Its id.
 */
id: string, 
/**
 * What it's called.
 */
name: string, 
/**
 * What its card says it does.
 */
card: string, 
/**
 * The team it plays for: one of the game's.
 */
team: string, 
/**
 * Whether every game has it. Otherwise it may be dealt or not, like the game's own.
 */
always: boolean, 
/**
 * What it's asked at night, if it acts then.
 */
asks: string | null, 
/**
 * What it can do.
 */
abilities: Array<Pattern>, };

/**
 * Something that has to be so for a rule to do anything.
 */
export type Only = { "is": "side", 
/**
 * The team.
 */
team: string, } | { "is": "at-most", 
/**
 * How many: 2 to 20.
 */
living: number, } | { "is": "at-least", 
/**
 * How many: 2 to 20.
 */
living: number, };

/**
 * One thing a role can do.
 */
export type Pattern = { "is": "learn-team", 
/**
 * Whether it's once a game, and not every night.
 */
once: boolean, } | { "is": "learn-role", 
/**
 * Whether it's once a game, and not every night.
 */
once: boolean, } | { "is": "count-neighbours", 
/**
 * The team.
 */
team: string, } | { "is": "kill", 
/**
 * Whether it's once a game, and not every night.
 */
once: boolean, } | { "is": "protect", 
/**
 * Whether it's once a game, and not every night.
 */
once: boolean, } | { "is": "judged", 
/**
 * Whether it's once a game, and not every night.
 */
once: boolean, } | { "is": "tough", 
/**
 * Whether only the first time.
 */
once: boolean, } | { "is": "seems", 
/**
 * The team.
 */
team: string, } | { "is": "votes", 
/**
 * How many.
 */
count: Votes, } | { "is": "missed" } | { "is": "rule" } & Rule;

/**
 * A pack to make: a game that comes with the app, with new roles.
 */
export type Recipe = { 
/**
 * The pack's id, which never changes once it's played.
 */
id: string, 
/**
 * What it's called.
 */
name: string, 
/**
 * The game it starts from, by id.
 */
base: string, 
/**
 * Which release of it this is, from 1. Any change can be a big one, so each is a whole number.
 */
release: number, 
/**
 * Who it's suitable for.
 */
rating: "everyone" | "teen" | "adult", 
/**
 * The new roles.
 */
roles: Array<NewRole>, };

/**
 * Something in a recipe that can't be made. Those about a role say which, counted from 0.
 */
export type RecipeProblem = { "why": "unknown-game" } | { "why": "bad-name" } | { "why": "role-count" } | { "why": "same-role", 
/**
 * Which.
 */
role: number, } | { "why": "bad-role-name", 
/**
 * Which.
 */
role: number, } | { "why": "bad-words", 
/**
 * Which.
 */
role: number, } | { "why": "unknown-team", 
/**
 * Which.
 */
role: number, } | { "why": "too-many-abilities", 
/**
 * Which.
 */
role: number, } | { "why": "bad-rule", 
/**
 * Which.
 */
role: number, } | { "why": "two-at-night", 
/**
 * Which.
 */
role: number, };

/**
 * Something that happens by itself.
 */
export type Rule = { 
/**
 * What sets it off.
 */
when: When, 
/**
 * What has to be so as well: all of these, and at most two.
 */
only: Array<Only>, 
/**
 * What happens.
 */
then: Then, 
/**
 * Whether it's once a game, and not every time.
 */
once: boolean, };

/**
 * What a rule does.
 */
export type Then = { "is": "learn-role" } | { "is": "vision" } | { "is": "count", 
/**
 * The team.
 */
team: string, } | { "is": "kill-neighbours" } | { "is": "guard" } | { "is": "join", 
/**
 * The team.
 */
team: string, } | { "is": "win" } | { "is": "lose" };

/**
 * How many votes one counts for, when it isn't one.
 */
export type Votes = "none" | "two" | "three";

/**
 * What sets a rule off.
 */
export type When = { "is": "dies", 
/**
 * Who.
 */
who: Who, 
/**
 * How.
 */
how: How, } | { "is": "night" } | { "is": "left", 
/**
 * How many: 2 to 20.
 */
living: number, };

/**
 * Whose death sets a rule off.
 */
export type Who = "me" | "neighbour" | "other";
