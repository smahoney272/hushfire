//! What the app is told of someone else, and what it's told and sends of what others see.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::account::protocol::{KudosCount, Picture};

/// How someone describes their own experience. Nothing checks it, and nothing is decided by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
#[sqlx(type_name = "text", rename_all = "kebab-case")]
pub enum Describes {
    /// They're new to games like these.
    New,
    /// They've played some.
    Some,
    /// They've played plenty.
    Plenty,
}

/// A game someone has played, by name alone.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, sqlx::FromRow)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct GamePlayed {
    /// The game, by its id.
    pub game: String,
    /// The fingerprint to fetch its words by, unless its pack came with the app.
    pub pack: Option<String>,
}

/// Whether someone comes to listed games they've a seat in, over six months.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Reliable {
    /// How many times they gave up a seat late.
    pub gave_up: u32,
    /// How many times they didn't come.
    pub absent: u32,
}

/// Someone's profile page, as someone who knows them sees it.
///
/// It never says how many games they've played, how often they won, what they were, who with or when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PersonView {
    /// What whoever's looking knows them as.
    pub name: String,
    /// Their pronouns, if they're shown them.
    pub pronouns: Option<String>,
    /// The picture they chose, or nothing for the one made from their name.
    pub picture: Option<Picture>,
    /// The id of their photo, if they've one and whoever's looking is shown photos in the space they share.
    #[cfg_attr(feature = "ts", ts(type = "string | null"))]
    pub photo: Option<Uuid>,
    /// How they describe their own experience.
    pub describes: Option<Describes>,
    /// The games they've played, or nothing if that isn't shown. It doesn't say why.
    pub games: Vec<GamePlayed>,
    /// What people have thanked them for, rounded down.
    pub kudos: Vec<KudosCount>,
    /// Whether they come to games they've a seat in, if they show it and there's anything to go by.
    pub reliable: Option<Reliable>,
}

/// `POST /api/account/shown`: what someone lets others see on their profile page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Shows {
    /// Whether it says which games they've played.
    pub games: bool,
    /// The games it leaves out, by id.
    pub hidden: Vec<String>,
    /// Whether it, and any game they list, say what people have thanked them for.
    pub kudos: bool,
    /// How they describe their own experience.
    pub describes: Option<Describes>,
    /// Whether it says if they come to games they've a seat in.
    pub record: bool,
}

/// What it is until someone chooses.
impl Default for Shows {
    fn default() -> Self {
        Self {
            games: true,
            hidden: Vec::new(),
            kudos: true,
            describes: None,
            record: false,
        }
    }
}

/// `GET /api/account/shown`: what someone chose, and what comes of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct OwnShown {
    /// What they chose.
    pub shows: Shows,
    /// Every game their page could name.
    pub games: Vec<GamePlayed>,
    /// Their page, as a friend sees it.
    pub page: PersonView,
    /// Whether the rules here keep the games someone their age has played to themself.
    pub games_kept_back: bool,
}
