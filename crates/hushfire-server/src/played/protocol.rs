//! What the app is told of someone's own games.

use hushfire_engine::screen::message::ViewUpdate;
use hushfire_engine::screen::reveal::When;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// `GET /api/account/games`: the games someone has played or run, for them alone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct YourGames {
    /// Whether their games are kept.
    pub keeps: bool,
    /// The games, the latest first.
    pub games: Vec<YourGame>,
    /// Those they've played with who are friends or in a space they share, as they know them. A game says which by their
    /// place in this list.
    pub people: Vec<String>,
}

/// A game that's over, as it went for someone who was in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct YourGame {
    /// What to ask to be taken out of it with. It's theirs alone, so it can't be compared with anyone else's.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// The game, by its id.
    pub game: String,
    /// The fingerprint to fetch its words by, unless its pack came with the app.
    pub pack: Option<String>,
    /// The rule changes it was played with.
    pub modifiers: Vec<String>,
    /// What its setup is called, if that's in the directory.
    pub setup: Option<String>,
    /// How many played.
    pub players: i16,
    /// Whether it had a Narrator.
    pub narrated: bool,
    /// When it started, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_at: i64,
    /// How long it lasted, in minutes.
    pub minutes: i32,
    /// The sides that won, by id. None if nobody did, or if it was won on points.
    pub sides: Vec<String>,
    /// Whether nobody won.
    pub drawn: bool,
    /// What they ended as, unless they ran it.
    pub ended: Option<YourEnd>,
    /// Whether they can look back on how it went.
    pub recap: bool,
    /// Who else was in it, by their places in the list of people.
    pub with: Vec<usize>,
}

/// What someone ended a game as.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct YourEnd {
    /// Their role, in a game that has them.
    pub role: Option<String>,
    /// Their side.
    pub side: Option<String>,
    /// Whether they won.
    pub won: bool,
}

/// `POST /api/account/games`: whether someone's games are kept. Turning it off takes them out of every one so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct KeepsGames {
    /// Whether they are.
    pub keeps: bool,
}

/// Who can see how the games in a space went, once they're over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
#[sqlx(type_name = "text", rename_all = "kebab-case")]
pub enum Recaps {
    /// Nobody. They aren't kept.
    Nobody,
    /// Those who played or ran one.
    Players,
    /// Every member of wherever it was played too.
    Members,
    /// Those, and anyone with a link that someone who was in the game made.
    Anyone,
}

/// `POST /api/spaces/{space}/recaps`: changes that. Going back to nobody deletes those there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ChooseRecaps {
    /// Who.
    pub who: Recaps,
}

/// `GET /api/spaces/{space}/games`: a game played in a space or one of its groups, for a member who may see how it went.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct GameThere {
    /// Which game this is.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// The game, by its id.
    pub game: String,
    /// The fingerprint to fetch its words by, unless its pack came with the app.
    pub pack: Option<String>,
    /// The group it was in, if it was in one.
    pub group: Option<String>,
    /// How many played.
    pub players: i16,
    /// When it started, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_at: i64,
    /// How long it lasted, in minutes.
    pub minutes: i32,
}

/// How a game went, for someone who may see it.
#[derive(Clone, Serialize)]
#[expect(
    missing_debug_implementations,
    reason = "what people write must not reach the server's logs"
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RecapView {
    /// The game, by its id.
    pub game: String,
    /// The fingerprint to fetch its words by, unless its pack came with the app.
    pub pack: Option<String>,
    /// When it started, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_at: i64,
    /// How long it lasted, in minutes.
    pub minutes: i32,
    /// What whoever's looking calls the player in each seat, by the seat's number. Nothing for anyone they don't know, or
    /// who has taken themself out of it.
    pub names: Vec<Option<String>>,
    /// The seat of whoever's looking, if they played.
    pub you: Option<u16>,
    /// Whether whoever's looking ran it.
    pub ran: bool,
    /// Its link, if they were in it and it can be shared.
    pub sharing: Option<Sharing>,
    /// What its Narrators wrote about it since.
    pub notes: Vec<RecapNote>,
    /// The whole game, as everyone in it was shown it once it was over.
    #[cfg_attr(feature = "ts", ts(type = "import(\"@hushfire/engine\").ViewUpdate"))]
    pub went: Box<ViewUpdate>,
}

/// Something to mark in a video of a game: a phase beginning, or its reveal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Chapter {
    /// The phase, or nothing for the reveal.
    #[cfg_attr(feature = "ts", ts(type = "import(\"@hushfire/engine\").When | null"))]
    pub when: Option<When>,
    /// When it was, in seconds since 1970.
    pub at: u32,
}

/// How a game that can be shared is, for someone who was in it.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[expect(
    missing_debug_implementations,
    reason = "whoever has the link can open it"
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Sharing {
    /// The secret in its link, if it has one now.
    pub link: Option<String>,
}

/// `POST /api/account/games/{game}/share`: makes its link, or turns it off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct SharingGame {
    /// Whether anyone with its link can see how it went.
    pub shared: bool,
}

/// `GET /api/recaps/{link}`: how a game went, for anyone with its link. It names nobody.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SharedRecap {
    /// The game, by its id.
    pub game: String,
    /// The fingerprint to fetch its words by, unless its pack came with the app.
    pub pack: Option<String>,
    /// When it started, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_at: i64,
    /// How long it lasted, in minutes.
    pub minutes: i32,
    /// The whole game, as everyone in it was shown it once it was over.
    #[cfg_attr(feature = "ts", ts(type = "import(\"@hushfire/engine\").ViewUpdate"))]
    pub went: Box<ViewUpdate>,
}

/// What a Narrator wrote about a game they ran, for whoever can look back on it.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[expect(
    missing_debug_implementations,
    reason = "what people write must not reach the server's logs"
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RecapNote {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What they wrote.
    pub words: String,
    /// Whether whoever's looking wrote it.
    pub mine: bool,
    /// Whether a moderator hid it from everyone else.
    pub hidden: bool,
}

/// `POST /api/account/games/{game}/note`: writing one, or changing it. With no words, it's taken out.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[expect(
    missing_debug_implementations,
    reason = "what people write must not reach the server's logs"
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct WritesNote {
    /// What they write.
    pub words: String,
}

/// `GET /api/spaces/{space}/stats`: what a space's games add up to, for whoever moderates it. It names nobody
/// ([ADR 0154](../../../../docs/adr/0154-space-stats.md)).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SpaceStats {
    /// How many games were played in each of the last 12 weeks, this one first.
    #[cfg_attr(feature = "ts", ts(type = "Array<number>"))]
    pub weeks: Vec<i64>,
    /// The games and setups played most in those weeks.
    pub games: Vec<GameCounted>,
    /// How many people are in the space.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub members: i64,
    /// How many of them joined in the last 30 days.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub joined: i64,
    /// How many of them were in a game there in the last 30 days, of those who keep their games. Nothing if that's
    /// fewer than five.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub active: Option<i64>,
    /// How many people came to its listed games. Nothing if there were fewer than five seats.
    pub turnout: Option<TurnedOut>,
}

/// How often a game was played with one setup, or with none that's in the directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct GameCounted {
    /// The game, by its id.
    pub game: String,
    /// The fingerprint to fetch its words by, unless its pack came with the app.
    pub pack: Option<String>,
    /// What its setup is called.
    pub setup: Option<String>,
    /// How many times.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub games: i64,
}

/// What became of the seats in listed games.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::FromRow)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TurnedOut {
    /// How many times someone came.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub came: i64,
    /// How many times someone gave up their seat late.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub gave_up: i64,
    /// How many times someone didn't come.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub absent: i64,
}
