//! What the app is told of packs, for those who install them.

use hushfire_board::check::{ContentTag, Rating};
use hushfire_board::words::PackWords;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A pack, as it describes itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PackAbout {
    /// Its id, such as `werewolf`.
    pub id: String,
    /// Its version, such as `1.2.0`.
    pub version: String,
    /// The fingerprint of this exact version.
    pub fingerprint: String,
    /// The licence it's shared under, as an SPDX expression.
    pub licence: String,
    /// The work it's adapted from, if it isn't original.
    pub adapted: Option<AdaptedFrom>,
    /// Who it's suitable for.
    #[cfg_attr(feature = "ts", ts(type = "\"everyone\" | \"teen\" | \"adult\""))]
    pub rating: Rating,
    /// What it contains that people may want to know about before they play.
    #[cfg_attr(
        feature = "ts",
        ts(
            type = "Array<\"death\" | \"violence\" | \"horror\" | \"alcohol-and-drugs\" | \"strong-language\" | \"romance\" | \"religion\">"
        )
    )]
    pub contains: Vec<ContentTag>,
    /// Its games, by id in the games' catalog.
    pub games: Vec<String>,
    /// Its scripts, for whoever installs it to read.
    pub scripts: Vec<PackScript>,
}

/// A calculation a pack does with a script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PackScript {
    /// Its name.
    pub name: String,
    /// What's written in it.
    pub source: String,
}

/// The work a pack is adapted from, in its author's words. Nothing here has been checked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AdaptedFrom {
    /// Its title.
    pub title: String,
    /// Who made it.
    pub author: String,
    /// Where it is.
    pub url: String,
    /// Its licence.
    pub licence: String,
}

/// What checking an uploaded pack found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PackReport {
    /// The pack, if it could be read.
    pub pack: Option<PackAbout>,
    /// Its games and its text, to name them with.
    #[cfg_attr(
        feature = "ts",
        ts(type = "import(\"@hushfire/engine/games\").PackWords | null")
    )]
    pub words: Option<PackWords>,
    /// The version of it that's installed now, if it is.
    pub installed: Option<String>,
    /// What the compiler found, for its author.
    pub problems: Vec<PackProblem>,
    /// Its pictures, for an operator to look at before they're shown to anyone
    /// ([ADR 0109](../../../../docs/adr/0109-pack-pictures.md)). None in a space's, which are never shown.
    pub pictures: Vec<PackPicture>,
    /// Whether an operator has to say yes first, because it has scripts and it's for a space.
    pub waits: bool,
    /// Whether it has scripts and goes into the space without that, because whoever's adding it is trusted
    /// ([ADR 0146](../../../../docs/adr/0146-trusted-pack-publishers.md)).
    pub trusted: bool,
    /// Why it can't be installed, if it can't.
    pub refused: Option<PackRefused>,
}

/// A picture in a pack that's being checked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PackPicture {
    /// Its name in the pack's `art/`, such as `seer.svg`.
    pub name: String,
    /// The whole picture, as a `data:` address.
    pub address: String,
}

/// Something the compiler found in a pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PackProblem {
    /// Whether the pack can't be installed until it's fixed.
    pub stops: bool,
    /// The file it's in, if it's in one.
    pub file: Option<String>,
    /// The line, counted from 1.
    pub line: Option<u32>,
    /// What it is. The compiler speaks English only.
    pub says: String,
}

/// Why a pack can't be installed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "why", rename_all = "kebab-case")]
pub enum PackRefused {
    /// The file isn't a zip of a pack.
    Unreadable,
    /// It holds too much.
    TooLarge,
    /// It doesn't compile.
    Broken,
    /// It has no setups.
    NoGames,
    /// It has the name of a pack that comes with the app.
    NameTaken,
    /// One of its games would have the id of another pack's.
    GameTaken {
        /// The id.
        game: String,
    },
    /// Its name and a setup's are too long together.
    LongName {
        /// The setup.
        setup: String,
    },
    /// The instance file doesn't accept a licence it depends on.
    Licence {
        /// Which.
        licence: String,
    },
    /// It has words that aren't allowed here.
    Words {
        /// The texts they're in.
        texts: Vec<String>,
    },
    /// The space has as many packs as it can.
    TooMany,
    /// This version was taken down here.
    TakenDown,
    /// It's the version that's installed.
    Installed,
    /// It has the installed version's number, and isn't the same.
    SameNumber,
    /// More has changed than its number says.
    Understated {
        /// What kind of release it has to be.
        #[cfg_attr(feature = "ts", ts(type = "\"minor\" | \"major\""))]
        needed: String,
        /// The changes that need it, in English.
        because: Vec<String>,
    },
}

/// Which pack to stop offering. What `POST /api/console/packs/remove` takes, and a space's.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct RemovingPack {
    /// Its id.
    pub pack: String,
}

/// Where a pack a space asked an operator about is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "at", rename_all = "kebab-case")]
pub enum PackAsked {
    /// An operator hasn't looked yet.
    Waiting,
    /// An operator wouldn't.
    Refused {
        /// Why, in their words.
        because: String,
    },
}

/// `GET /api/spaces/{space}/packs`: a pack a space has added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SpacePack {
    /// The pack.
    #[serde(flatten)]
    #[cfg_attr(feature = "ts", ts(flatten))]
    pub about: PackAbout,
    /// Whether asking for everyone to have it offers it to them at once, because whoever's looking is trusted.
    pub trusted: bool,
    /// Where it is with being offered to everyone, if they've asked.
    pub asked: Option<PackAsked>,
}

/// `GET /api/spaces/{space}/packs/requests`: a pack with scripts a space has asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PackRequest {
    /// What adding it now would find.
    pub report: PackReport,
    /// Where it is.
    pub asked: PackAsked,
}

/// Asks for a space's pack to be offered to everyone, or stops asking. What `POST /api/spaces/{space}/packs/ask` takes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct AskingForPack {
    /// Its id.
    pub pack: String,
    /// Whether they ask.
    pub ask: bool,
}

/// `GET /api/console/packs/asked`: a pack a space asks for, or asks to have offered to everyone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PackWaiting {
    /// The space.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub space: Uuid,
    /// What it's called.
    pub space_name: String,
    /// Whether everyone would have it. If not, it's one with scripts that the space wants for itself.
    pub everyone: bool,
    /// Since when, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub asked: i64,
    /// What installing it would find.
    pub report: PackReport,
}

/// An operator's answer. What `POST /api/console/packs/asked` takes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct AnsweringPack {
    /// The space that asked.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub space: Uuid,
    /// The fingerprint of the version they looked at.
    pub fingerprint: String,
    /// Whether it was asked for on everyone's behalf.
    pub everyone: bool,
    /// Why not, which the space is told. With none, it's installed for whoever it was asked for.
    pub refuse: Option<String>,
}
