// Generated from the Rust types by crates/hushfire-server/examples/typescript.rs. Don't edit.

/**
 * A setup kept to play again.
 */
export type KeptSetup = { 
/**
 * What it's called.
 */
name: string, 
/**
 * The game, by its id.
 */
game: string, 
/**
 * The rule changes it's played with.
 */
modifiers: Array<Name>, 
/**
 * What's changed of the game's setup.
 */
changes: import("@hushfire/engine/board").SetupChanges, };

/**
 * `POST /api/setups/like`: liking a setup, or not any more.
 */
export type Liking = { 
/**
 * Its [`PublishedSetup::key`].
 */
key: string, 
/**
 * Whether they like it.
 */
likes: boolean, };

/**
 * A pack-defined identifier, such as a phase, module, fact or event name.
 *
 * Lower-case ASCII letters and digits, joined by single hyphens, at most [`MAX_NAME_LEN`] bytes:
 * `night`, `nominate-and-vote`, `holds-token`. The restriction keeps free text out of events.
 *
 * Names that come from packs or the network are checked with [`Name::new`]. Names fixed in code,
 * such as a module's own identifier, use [`name!`](crate::name), which checks them when the
 * crate compiles and needs no error handling.
 */
export type Name = string;

/**
 * How many can play.
 */
export type Players = { 
/**
 * The fewest.
 */
least: number, 
/**
 * The most.
 */
most: number, };

/**
 * The answer when one wasn't.
 */
export type PublishRefusal = { 
/**
 * Why.
 */
reason: PublishRefused, };

/**
 * Why a setup wasn't published or taken out.
 */
export type PublishRefused = "signed-out" | "not-found" | "not-here" | "bad-setup" | "name-blocked" | "there-already" | "too-many" | "too-many-today" | "unavailable";

/**
 * One anyone here can start from. Who published it isn't said.
 */
export type PublishedSetup = { 
/**
 * Its id, or nothing if a game comes with it.
 */
id: string | null, 
/**
 * What's played, however it's named, for liking it.
 */
key: string, 
/**
 * It. One a game comes with has no name of its own.
 */
setup: KeptSetup, 
/**
 * How many can play, or nothing if the game has changed and it can't be played now. Only whoever published it is
 * shown that.
 */
players: Players | null, 
/**
 * How many roles it draws from.
 */
roles: number, 
/**
 * How many of those ask more of whoever plays them, as their pack says.
 */
complex: number, 
/**
 * Whether whoever asks published it.
 */
mine: boolean, 
/**
 * Whether a moderator hid it from everyone else.
 */
hidden: boolean, 
/**
 * When it was published, in seconds since 1970.
 */
at: number, 
/**
 * How many online games have been played with it.
 */
plays: number, 
/**
 * How many people like it.
 */
likes: number, 
/**
 * Whether whoever asks has played or run it, and so can like it.
 */
played: boolean, 
/**
 * Whether they like it.
 */
liked: boolean, };

/**
 * `GET /api/setups`: what someone can start from here.
 */
export type PublishedSetups = { 
/**
 * Whether people can publish theirs here.
 */
publishes: boolean, 
/**
 * Those the games come with, then what people have published, the last first.
 */
setups: Array<PublishedSetup>, };

/**
 * Deleting one, or taking it out of a space.
 */
export type RemovingSetup = { 
/**
 * What it's called.
 */
name: string, };

/**
 * One shared in a space, as someone who runs its games sees it.
 */
export type SharedSetup = { 
/**
 * It.
 */
setup: KeptSetup, 
/**
 * What whoever shared it is called there, if they're still in the space.
 */
by: string | null, 
/**
 * Whether they can take it out.
 */
removes: boolean, };
