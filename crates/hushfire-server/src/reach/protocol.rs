//! What the app sends and is told about who can reach someone.

use serde::{Deserialize, Serialize};

use crate::safety::Tie;

/// Who can write to someone. It never lets in anyone the settings here don't.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
#[sqlx(type_name = "text", rename_all = "kebab-case")]
pub enum Writers {
    /// Anyone who can here.
    Everyone,
    /// Friends, and people in a space they share.
    Members,
    /// Friends.
    Friends,
    /// Nobody.
    Nobody,
}

/// Who can ask someone to be friends. It never lets in anyone the settings here don't.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
#[sqlx(type_name = "text", rename_all = "kebab-case")]
pub enum Askers {
    /// Anyone who can here.
    Everyone,
    /// People in a space they share.
    Members,
    /// Nobody.
    Nobody,
}

/// Who sees something about someone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
#[sqlx(type_name = "text", rename_all = "kebab-case")]
pub enum Seers {
    /// Friends, and people in a space they share.
    Members,
    /// Friends.
    Friends,
    /// Nobody.
    Nobody,
}

impl Writers {
    /// Whether these include someone they know like this.
    #[must_use]
    pub const fn include(self, tie: Tie) -> bool {
        match self {
            Self::Everyone => true,
            Self::Members => !matches!(tie, Tie::Strangers),
            Self::Friends => matches!(tie, Tie::Friends),
            Self::Nobody => false,
        }
    }
}

impl Askers {
    /// Whether these include someone they know like this.
    #[must_use]
    pub const fn include(self, tie: Tie) -> bool {
        match self {
            Self::Everyone => true,
            Self::Members => !matches!(tie, Tie::Strangers),
            Self::Nobody => false,
        }
    }
}

impl Seers {
    /// Whether these include someone they know like this.
    #[must_use]
    pub const fn include(self, tie: Tie) -> bool {
        match self {
            Self::Members => !matches!(tie, Tie::Strangers),
            Self::Friends => matches!(tie, Tie::Friends),
            Self::Nobody => false,
        }
    }
}

/// `GET` and `POST /api/account/reach`: who can reach someone, and who sees what they do. Only they see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Reach {
    /// Who can write to them, and so whom they can write to.
    pub messages: Writers,
    /// Who can ask to be friends.
    pub requests: Askers,
    /// Who sees that they're in a game. Never which.
    pub status: Seers,
    /// Who sees the friends they have in common.
    pub friends: Seers,
}

/// What it is until someone chooses.
impl Default for Reach {
    fn default() -> Self {
        Self {
            messages: Writers::Everyone,
            requests: Askers::Everyone,
            status: Seers::Friends,
            friends: Seers::Nobody,
        }
    }
}

/// What someone lets another see of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Doing {
    /// That they're in an online game. It's false too for someone who doesn't show it.
    pub in_game: bool,
    /// The friends both have, as whoever looks knows them, if both of the others show it.
    pub in_common: Vec<String>,
}
