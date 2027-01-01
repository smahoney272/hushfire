// Generated from the Rust types by crates/hushfire-server/examples/typescript.rs. Don't edit.

/**
 * The work a pack is adapted from, in its author's words. Nothing here has been checked.
 */
export type AdaptedFrom = { 
/**
 * Its title.
 */
title: string, 
/**
 * Who made it.
 */
author: string, 
/**
 * Where it is.
 */
url: string, 
/**
 * Its licence.
 */
licence: string, };

/**
 * An operator's answer. What `POST /api/console/packs/asked` takes.
 */
export type AnsweringPack = { 
/**
 * The space that asked.
 */
space: string, 
/**
 * The fingerprint of the version they looked at.
 */
fingerprint: string, 
/**
 * Whether it was asked for on everyone's behalf.
 */
everyone: boolean, 
/**
 * Why not, which the space is told. With none, it's installed for whoever it was asked for.
 */
refuse: string | null, };

/**
 * Asks for a space's pack to be offered to everyone, or stops asking. What `POST /api/spaces/{space}/packs/ask` takes.
 */
export type AskingForPack = { 
/**
 * Its id.
 */
pack: string, 
/**
 * Whether they ask.
 */
ask: boolean, };

/**
 * A pack, as it describes itself.
 */
export type PackAbout = { 
/**
 * Its id, such as `werewolf`.
 */
id: string, 
/**
 * Its version, such as `1.2.0`.
 */
version: string, 
/**
 * The fingerprint of this exact version.
 */
fingerprint: string, 
/**
 * The licence it's shared under, as an SPDX expression.
 */
licence: string, 
/**
 * The work it's adapted from, if it isn't original.
 */
adapted: AdaptedFrom | null, 
/**
 * Who it's suitable for.
 */
rating: "everyone" | "teen" | "adult", 
/**
 * What it contains that people may want to know about before they play.
 */
contains: Array<"death" | "violence" | "horror" | "alcohol-and-drugs" | "strong-language" | "romance" | "religion">, 
/**
 * Its games, by id in the games' catalog.
 */
games: Array<string>, 
/**
 * Its scripts, for whoever installs it to read.
 */
scripts: Array<PackScript>, };

/**
 * Where a pack a space asked an operator about is.
 */
export type PackAsked = { "at": "waiting" } | { "at": "refused", 
/**
 * Why, in their words.
 */
because: string, };

/**
 * A picture in a pack that's being checked.
 */
export type PackPicture = { 
/**
 * Its name in the pack's `art/`, such as `seer.svg`.
 */
name: string, 
/**
 * The whole picture, as a `data:` address.
 */
address: string, };

/**
 * Something the compiler found in a pack.
 */
export type PackProblem = { 
/**
 * Whether the pack can't be installed until it's fixed.
 */
stops: boolean, 
/**
 * The file it's in, if it's in one.
 */
file: string | null, 
/**
 * The line, counted from 1.
 */
line: number | null, 
/**
 * What it is. The compiler speaks English only.
 */
says: string, };

/**
 * Why a pack can't be installed.
 */
export type PackRefused = { "why": "unreadable" } | { "why": "too-large" } | { "why": "broken" } | { "why": "no-games" } | { "why": "name-taken" } | { "why": "game-taken", 
/**
 * The id.
 */
game: string, } | { "why": "long-name", 
/**
 * The setup.
 */
setup: string, } | { "why": "licence", 
/**
 * Which.
 */
licence: string, } | { "why": "words", 
/**
 * The texts they're in.
 */
texts: Array<string>, } | { "why": "too-many" } | { "why": "taken-down" } | { "why": "installed" } | { "why": "same-number" } | { "why": "understated", 
/**
 * What kind of release it has to be.
 */
needed: "minor" | "major", 
/**
 * The changes that need it, in English.
 */
because: Array<string>, };

/**
 * What checking an uploaded pack found.
 */
export type PackReport = { 
/**
 * The pack, if it could be read.
 */
pack: PackAbout | null, 
/**
 * Its games and its text, to name them with.
 */
words: import("@hushfire/engine/games").PackWords | null, 
/**
 * The version of it that's installed now, if it is.
 */
installed: string | null, 
/**
 * What the compiler found, for its author.
 */
problems: Array<PackProblem>, 
/**
 * Its pictures, for an operator to look at before they're shown to anyone
 * ([ADR 0109](../../../../docs/adr/0109-pack-pictures.md)). None in a space's, which are never shown.
 */
pictures: Array<PackPicture>, 
/**
 * Whether an operator has to say yes first, because it has scripts and it's for a space.
 */
waits: boolean, 
/**
 * Whether it has scripts and goes into the space without that, because whoever's adding it is trusted
 * ([ADR 0146](../../../../docs/adr/0146-trusted-pack-publishers.md)).
 */
trusted: boolean, 
/**
 * Why it can't be installed, if it can't.
 */
refused: PackRefused | null, };

/**
 * `GET /api/spaces/{space}/packs/requests`: a pack with scripts a space has asked for.
 */
export type PackRequest = { 
/**
 * What adding it now would find.
 */
report: PackReport, 
/**
 * Where it is.
 */
asked: PackAsked, };

/**
 * A calculation a pack does with a script.
 */
export type PackScript = { 
/**
 * Its name.
 */
name: string, 
/**
 * What's written in it.
 */
source: string, };

/**
 * `GET /api/console/packs/asked`: a pack a space asks for, or asks to have offered to everyone.
 */
export type PackWaiting = { 
/**
 * The space.
 */
space: string, 
/**
 * What it's called.
 */
space_name: string, 
/**
 * Whether everyone would have it. If not, it's one with scripts that the space wants for itself.
 */
everyone: boolean, 
/**
 * Since when, in seconds since 1970.
 */
asked: number, 
/**
 * What installing it would find.
 */
report: PackReport, };

/**
 * Which pack to stop offering. What `POST /api/console/packs/remove` takes, and a space's.
 */
export type RemovingPack = { 
/**
 * Its id.
 */
pack: string, };

/**
 * `GET /api/spaces/{space}/packs`: a pack a space has added.
 */
export type SpacePack = { 
/**
 * Whether asking for everyone to have it offers it to them at once, because whoever's looking is trusted.
 */
trusted: boolean, 
/**
 * Where it is with being offered to everyone, if they've asked.
 */
asked: PackAsked | null, 
/**
 * Its id, such as `werewolf`.
 */
id: string, 
/**
 * Its version, such as `1.2.0`.
 */
version: string, 
/**
 * The fingerprint of this exact version.
 */
fingerprint: string, 
/**
 * The licence it's shared under, as an SPDX expression.
 */
licence: string, 
/**
 * The work it's adapted from, if it isn't original.
 */
adapted: AdaptedFrom | null, 
/**
 * Who it's suitable for.
 */
rating: "everyone" | "teen" | "adult", 
/**
 * What it contains that people may want to know about before they play.
 */
contains: Array<"death" | "violence" | "horror" | "alcohol-and-drugs" | "strong-language" | "romance" | "religion">, 
/**
 * Its games, by id in the games' catalog.
 */
games: Array<string>, 
/**
 * Its scripts, for whoever installs it to read.
 */
scripts: Array<PackScript>, };
