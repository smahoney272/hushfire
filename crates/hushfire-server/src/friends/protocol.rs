//! What the app sends and is told about friends.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::reach::protocol::Doing;

/// Someone's friends and those who'd be, as only they see them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FriendsView {
    /// Their friends, by name.
    pub friends: Vec<Friend>,
    /// Those who asked them, the latest first.
    pub asking: Vec<Known>,
    /// Those they asked who haven't said yes. It's the same if one said no.
    pub asked: Vec<Known>,
    /// Those they played with in the last 30 days and could ask, the latest first.
    pub played: Vec<Known>,
    /// Whether they can write to their friends here.
    pub writes_to_friends: bool,
    /// Whether they can write to people they only played with.
    pub writes_to_played: bool,
}

/// A friend, and what they let their friends see.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Friend {
    /// Who.
    #[serde(flatten)]
    pub known: Known,
    /// What they're doing.
    #[serde(flatten)]
    pub doing: Doing,
}

/// Someone they know, by the name they know them as.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Known {
    /// Which of theirs this is. It says nothing of who the person is elsewhere.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What the person was called where they met.
    pub name: String,
    /// Since when, or when they last played, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub since: i64,
}

/// `POST /api/friends/ask`: whom to ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Befriending {
    /// Someone they played with lately.
    Played(#[cfg_attr(feature = "ts", ts(type = "string"))] Uuid),
    /// A member of a space they're in.
    Member {
        /// The space.
        #[cfg_attr(feature = "ts", ts(type = "string"))]
        space: Uuid,
        /// Which member.
        #[cfg_attr(feature = "ts", ts(type = "string"))]
        member: Uuid,
    },
}
