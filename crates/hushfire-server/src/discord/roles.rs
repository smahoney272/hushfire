//! The roles of Discord servers, and who has them.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::api::{Bot, BotError, Snowflake};

/// What Discord answers about someone who isn't on the server.
const UNKNOWN_MEMBER: u64 = 10_007;

/// A role on a Discord server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DiscordRole {
    /// Its id.
    pub id: Snowflake,
    /// What it's called.
    pub name: String,
}

#[derive(Deserialize)]
struct SaidRole {
    id: Snowflake,
    name: String,
    #[serde(default)]
    position: i64,
    /// Whether it's another bot's own, or Discord's for those who boost the server.
    #[serde(default)]
    managed: bool,
}

#[derive(Deserialize)]
struct SaidMember {
    roles: BTreeSet<Snowflake>,
}

impl Bot {
    /// The roles of a server that somebody gives out, the highest first. The one that everyone has isn't here.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord doesn't say.
    pub async fn roles_on(&self, guild: &Snowflake) -> Result<Vec<DiscordRole>, BotError> {
        let mut all: Vec<SaidRole> = self.read(&format!("/guilds/{guild}/roles")).await?;
        all.retain(|role| !role.managed && role.id != *guild);
        all.sort_by(|a, b| (b.position, &a.id).cmp(&(a.position, &b.id)));
        let told = all.into_iter().map(|role| DiscordRole {
            id: role.id,
            name: role.name,
        });
        Ok(told.collect())
    }

    /// The roles someone has on a server: none, if they aren't on it.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord doesn't say.
    pub async fn roles_held(
        &self,
        guild: &Snowflake,
        who: &Snowflake,
    ) -> Result<BTreeSet<Snowflake>, BotError> {
        let said: Result<SaidMember, _> =
            self.read(&format!("/guilds/{guild}/members/{who}")).await;
        match said {
            Ok(member) => Ok(member.roles),
            Err(BotError::Refused {
                code: UNKNOWN_MEMBER,
                ..
            }) => Ok(BTreeSet::new()),
            Err(error) => Err(error),
        }
    }
}
