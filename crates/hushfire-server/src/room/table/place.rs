//! The rules a room goes by, and who may be in it: the instance's, or those of the space or group it's in
//! ([ADR 0055](../../../../../docs/adr/0055-spaces-and-groups-in-the-database.md)).

use std::sync::Arc;

use uuid::Uuid;

use super::TableError;
use crate::listings::Comes;
use crate::moderation::Role;
use crate::room::protocol::{Entry, LobbyPlace};
use crate::room::quick;
use crate::room::store::Part;
use crate::safety::{Policy, Rules};
use crate::spaces::store::access;
use crate::spaces::{Permission, Place, members};
use crate::{db, listings};

/// The rules a room goes by.
#[derive(Debug)]
pub(super) struct HouseRules {
    instance: Rules,
    /// The space or group the room is in. A private room has none, and goes by the instance's.
    here: Option<Here>,
    /// Those who were put together to play in it, and the room, if they were.
    party: Option<(Uuid, String)>,
}

#[derive(Debug)]
struct Here {
    place: Place,
    name: String,
    policy: Arc<Policy>,
    /// The listing whose game this is the room of, and the room.
    listing: Option<(Uuid, String)>,
}

impl HouseRules {
    /// Reads the rules for a room in a place, whose name is with it.
    pub(super) async fn open(
        instance: Rules,
        place: Option<(Place, String)>,
        listing: Option<(Uuid, String)>,
        party: Option<(Uuid, String)>,
    ) -> Result<Self, TableError> {
        let here = match place {
            None => {
                instance.read().await?;
                None
            }
            Some((place, name)) => {
                let policy = Arc::new(instance.read_in(place).await?);
                Some(Here {
                    place,
                    name,
                    policy,
                    listing,
                })
            }
        };
        Ok(Self {
            instance,
            here,
            party,
        })
    }

    /// Reads them again.
    pub(super) async fn read(&mut self) -> Result<(), TableError> {
        match &mut self.here {
            None => {
                self.instance.read().await?;
            }
            Some(here) => here.policy = Arc::new(self.instance.read_in(here.place).await?),
        }
        Ok(())
    }

    /// Them, as they were last read.
    pub(super) fn last_read(&self) -> Arc<Policy> {
        match &self.here {
            None => self.instance.last_read(),
            Some(here) => Arc::clone(&here.policy),
        }
    }

    /// Whether the room is only for the members of a place.
    pub(super) const fn is_for_members(&self) -> bool {
        self.here.is_some()
    }

    /// Whether the room is a listed game's.
    pub(super) fn is_listed(&self) -> bool {
        self.here
            .as_ref()
            .is_some_and(|here| here.listing.is_some())
    }

    /// Who can come in, if the room is in no space or group.
    pub(super) const fn entry(&self) -> Entry {
        if self.party.is_some() {
            Entry::Matched
        } else {
            Entry::Link
        }
    }

    /// Whether the people in the room came as strangers, and not by a link someone sent them.
    pub(super) fn is_among_strangers(&self) -> bool {
        self.is_listed() || self.party.is_some()
    }

    /// The space or group the room is in, if it's in one.
    pub(super) fn place(&self) -> Option<Place> {
        self.here.as_ref().map(|here| here.place)
    }

    /// Where the room is, as its lobby says.
    pub(super) fn shown(&self) -> Option<LobbyPlace> {
        self.here.as_ref().map(|here| LobbyPlace {
            name: here.name.clone(),
            group: matches!(here.place, Place::Group(_)),
            listed: here.listing.is_some(),
        })
    }

    /// Whether the place lets an account take part in its games now.
    pub(super) async fn takes(&self, account: Option<Uuid>) -> Result<bool, TableError> {
        Ok(self.comes_as(account).await?.is_some())
    }

    /// What an account is in the room, if the place lets it take part in its games now. A private room takes anyone who
    /// has its link, unless it's for people who were put together. A listed game's takes those who have a seat in the game or stand by for it, and keeps whoever's in
    /// it, unless they've been banned from the place or are an adult whom a teens-only one is closed to.
    pub(super) async fn comes_as(&self, account: Option<Uuid>) -> Result<Option<Part>, TableError> {
        if let Some((party, room)) = &self.party {
            let Some(account) = account else {
                return Ok(None);
            };
            let tenant = self.instance.tenant();
            let mut tx = db::begin(self.instance.db(), tenant).await?;
            let theirs = quick::store::is_in(&mut tx, tenant, (*party, room), account).await?;
            return Ok(theirs.then_some(Part::Player));
        }
        let listed = self.here.as_ref().zip(account);
        let Some((here, account)) = listed.filter(|(here, _)| here.listing.is_some()) else {
            let may = self.may(account, Permission::TakePart).await?;
            return Ok(may.then_some(Part::Player));
        };
        let tenant = self.instance.tenant();
        let mut tx = db::begin(self.instance.db(), tenant).await?;
        let access = access(&mut tx, tenant, account, here.place).await?;
        if access.is_none_or(|one| one.banned.is_some() || one.kept_out.is_some()) {
            return Ok(None);
        }
        let Some((listing, room)) = &here.listing else {
            return Ok(None);
        };
        let comes = listings::comes_to(&mut tx, tenant, (*listing, room), account).await?;
        Ok(comes.map(|comes| match comes {
            Comes::ToPlay => Part::Player,
            Comes::ToStandBy => Part::Standby,
        }))
    }

    /// Notes that someone has come to a listed game's room, whatever becomes of them there.
    pub(super) async fn came(&self, account: Option<Uuid>) -> Result<(), TableError> {
        let listing = self.here.as_ref().and_then(|here| here.listing.as_ref());
        if let Some(((listing, _), account)) = listing.zip(account) {
            let tenant = self.instance.tenant();
            let mut tx = db::begin(self.instance.db(), tenant).await?;
            listings::came(&mut tx, tenant, (*listing, account)).await?;
            tx.commit().await?;
        }
        Ok(())
    }

    async fn may(&self, account: Option<Uuid>, what: Permission) -> Result<bool, TableError> {
        let Some(here) = &self.here else {
            return Ok(true);
        };
        let Some(account) = account else {
            return Ok(false);
        };
        let tenant = self.instance.tenant();
        let mut tx = db::begin(self.instance.db(), tenant).await?;
        let access = access(&mut tx, tenant, account, here.place).await?;
        Ok(access.is_some_and(|access| access.may(what)))
    }

    /// The role that lets an account moderate the place, if it does. Nobody moderates a private room this way.
    pub(super) async fn moderates(
        &self,
        account: Option<Uuid>,
    ) -> Result<Option<Role>, TableError> {
        let Some((here, account)) = self.here.as_ref().zip(account) else {
            return Ok(None);
        };
        let tenant = self.instance.tenant();
        let mut tx = db::begin(self.instance.db(), tenant).await?;
        let access = access(&mut tx, tenant, account, here.place).await?;
        let moderates = access.filter(|access| access.may(Permission::Moderate));
        Ok(moderates.map(|access| access.acted_as(Permission::Moderate)))
    }

    /// Whether the place lets an account run games there. Anyone can in a private room.
    pub(super) async fn may_run_games(&self, account: Option<Uuid>) -> Result<bool, TableError> {
        self.may(account, Permission::RunGames).await
    }

    /// The same, if someone who may run them alone is beside them.
    pub(super) async fn may_run_beside(&self, account: Option<Uuid>) -> Result<bool, TableError> {
        self.may(account, Permission::RunBeside).await
    }

    /// Whether another member of the space is called this, so nobody plays there as someone else.
    pub(super) async fn is_anothers_name(
        &self,
        name: &str,
        account: Option<Uuid>,
    ) -> Result<bool, TableError> {
        let (Some(here), Some(account)) = (&self.here, account) else {
            return Ok(false);
        };
        let tenant = self.instance.tenant();
        let mut tx = db::begin(self.instance.db(), tenant).await?;
        Ok(members::is_anothers_name(&mut tx, tenant, here.place, name, account).await?)
    }
}
