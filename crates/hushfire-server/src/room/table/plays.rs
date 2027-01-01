//! The game a room plays, from the packs installed
//! ([ADR 0099](../../../../../docs/adr/0099-storing-packs.md)).
//!
//! A game being played has its own copy of its pack. This is for the room's next one, so it's read again
//! as each starts, and what the lobby said of it holds until everyone has been told otherwise. The room follows a new
//! version that plays the same, and its Narrator chooses about one that doesn't
//! ([ADR 0011](../../../../../docs/adr/0011-pack-versioning.md)).

use std::collections::BTreeSet;

use hushfire_board::board::{cameras, changed_limits, player_limits, private_talk};
use hushfire_board::catalog::Entry;
use hushfire_board::update::{Difference, differences};
use hushfire_board::words::fetched_by;
use hushfire_board::{CameraUse, PlayerLimits, PrivateTalk, SetupChanges, TeamId};
use hushfire_engine::id::Name;

use super::{Table, TableError};
use crate::packs::Packs;
use crate::room::protocol::{NewerPack, PackChange, PackChanged};
use crate::safety::Audience;
use crate::spaces::SpaceId;

/// Which game a room plays.
#[derive(Debug, Clone)]
pub(super) struct Choice {
    /// Its id in the games' catalog.
    pub(super) id: String,
    /// The version of its pack, by its fingerprint, unless that comes with the app.
    pub(super) pack: Option<String>,
    /// Its modifiers.
    pub(super) modifiers: BTreeSet<Name>,
    /// What's changed of its setup.
    pub(super) changes: SetupChanges,
}

/// What a room's next game is played with.
pub(super) struct Plays {
    /// Its id in the games' catalog.
    pub(super) id: String,
    /// The game, unless its pack has been taken out or isn't for this audience any more.
    pub(super) game: Option<Entry>,
    /// A version of its pack that plays differently, for the Narrator to choose.
    pub(super) newer: Option<Box<NewerPack>>,
    /// How many can play it: nobody, once it's gone.
    pub(super) limits: PlayerLimits,
    /// How its players talk in private.
    pub(super) private_talk: PrivateTalk,
    /// Where they may have their cameras on.
    pub(super) cameras: CameraUse,
    /// Its modifiers.
    pub(super) modifiers: BTreeSet<Name>,
    /// What's changed of its setup.
    pub(super) changes: SetupChanges,
}

impl Plays {
    /// The game a room has chosen, without its modifiers or changes if it doesn't take them, as after an update
    /// that took one away. An update can also make it unsuitable for this audience, and then it's gone from here.
    pub(super) async fn read(
        packs: &Packs,
        space: Option<SpaceId>,
        audience: Audience,
        Choice {
            id,
            pack,
            modifiers,
            changes,
        }: Choice,
    ) -> Result<Self, TableError> {
        let suits = |game: &Entry| audience.suits(game.pack().rating);
        let catalog = packs.catalog_in(space).await?;
        let mut game = catalog.find(&id).filter(|game| suits(game)).cloned();
        let mut newer = None;
        if let (Some(new), Some(had)) = (&game, pack)
            && let Some(offered) = fetched_by(new.compiled()).filter(|offered| *offered != had)
            // One that was taken down isn't kept, so there's nothing to choose between.
            && let Some(old) = packs.version(&had, &id).await?.filter(suits)
        {
            let changes = differences(&old, new);
            if !changes.is_empty() {
                newer = Some(Box::new(NewerPack {
                    pack: offered,
                    from: old.pack().version.to_string(),
                    to: new.pack().version.to_string(),
                    changes: changes.into_iter().map(told).collect(),
                }));
                game = Some(old);
            }
        }
        let (limits, changes) = match &game {
            Some(game) => match changed_limits(game, &changes) {
                Ok(limits) => (limits, changes),
                Err(_) => (player_limits(game)?, SetupChanges::default()),
            },
            None => (PlayerLimits { least: 1, most: 0 }, changes),
        };
        let taken = game.as_ref().is_some_and(|game| game.takes(&modifiers));
        Ok(Self {
            id,
            newer,
            limits,
            changes,
            private_talk: game.as_ref().map_or_default(private_talk),
            cameras: game.as_ref().map_or_default(cameras),
            modifiers: if taken { modifiers } else { BTreeSet::new() },
            game,
        })
    }

    /// The fingerprint its pack is fetched by, unless it comes with the app.
    pub(super) fn fetched_by(&self) -> Option<String> {
        fetched_by(self.game.as_ref()?.compiled())
    }
}

fn told(difference: Difference) -> PackChange {
    let (what, named) = match difference {
        Difference::RoleChanged(role) => (PackChanged::Changed, Some(format!("role-{role}"))),
        Difference::RoleRemoved(role) => (PackChanged::Removed, Some(format!("role-{role}"))),
        Difference::ModifierChanged(id) => (PackChanged::Changed, Some(format!("modifier-{id}"))),
        Difference::ModifierRemoved(id) => (PackChanged::Removed, Some(format!("modifier-{id}"))),
        Difference::Rules => (PackChanged::Rules, None),
    };
    PackChange { what, named }
}

impl Table {
    /// Reads the room's game again, and says whether the lobby told people something else of it.
    pub(super) async fn update_game(&mut self) -> Result<bool, TableError> {
        let pack = self.plays.fetched_by();
        self.play(pack).await
    }

    /// Plays the version of the game's pack the Narrator was told of, or tells them of a later one.
    pub(super) async fn play_version(&mut self, pack: String) -> Result<(), TableError> {
        // Only what they were told of, so nothing old or unsuitable comes back.
        if self.plays.newer.as_ref().is_some_and(|n| n.pack == pack) {
            self.play(Some(pack)).await?;
        }
        Ok(())
    }

    async fn play(&mut self, pack: Option<String>) -> Result<bool, TableError> {
        let had = self.plays.fetched_by();
        let choice = Choice {
            id: self.plays.id.clone(),
            pack,
            modifiers: self.plays.modifiers.clone(),
            changes: self.plays.changes.clone(),
        };
        let now = Plays::read(&self.packs, self.space, self.audience, choice).await?;
        let told = |plays: &Plays| {
            let modifiers = plays.modifiers.clone();
            (
                plays.limits,
                plays.private_talk,
                plays.cameras,
                modifiers,
                plays.changes.clone(),
                plays.newer.clone(),
            )
        };
        // It can only follow by itself to a version that plays differently if its own was taken down.
        let differs = match (&self.plays.game, &now.game) {
            (Some(before), Some(now)) => !differences(before, now).is_empty(),
            _ => false,
        };
        let changed = differs || told(&now) != told(&self.plays);
        self.plays = now;
        let has = self.plays.fetched_by();
        // One that's gone may come back, so the room remembers the version it had.
        if has != had && has.is_some() {
            self.store.play_version(has.as_deref()).await?;
        }
        Ok(changed)
    }

    /// The teams the room's game has.
    pub(super) fn teams(&self) -> Vec<TeamId> {
        self.plays.game.as_ref().map_or_default(Entry::teams)
    }
}
