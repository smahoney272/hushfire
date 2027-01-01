//! Where a new room goes: a space or a group, by its rules, or whoever opened it alone
//! ([ADR 0055](../../../../docs/adr/0055-spaces-and-groups-in-the-database.md)).

use std::sync::Arc;

use uuid::Uuid;

use super::protocol::{Introduction, JoinError, RoomPlace};
use super::{Refused, refuse, unavailable};
use crate::AppState;
use crate::db;
use crate::safety::{Audience, Policy};
use crate::spaces::routes::audience_of;
use crate::spaces::settings::SettingsError;
use crate::spaces::store::{Refused as NoPlace, SpaceError, access, personal_space, space_of};
use crate::spaces::{GroupId, Permission, Place, SpaceId, leagues, members};

/// Where a room is to be opened, and what it goes by there.
pub(super) struct Hosting {
    /// The space or group, unless it's a private room.
    place: Option<Place>,
    /// The space that's in, or is.
    pub(super) space: Option<SpaceId>,
    /// The rules in force there.
    pub(super) policy: Arc<Policy>,
    /// Who the room is for.
    pub(super) audience: Audience,
}

impl From<RoomPlace> for Place {
    fn from(place: RoomPlace) -> Self {
        match place {
            RoomPlace::Space(id) => Self::Space(SpaceId(id)),
            RoomPlace::Group(id) => Self::Group(GroupId(id)),
        }
    }
}

impl From<Place> for RoomPlace {
    fn from(place: Place) -> Self {
        match place {
            Place::Space(id) => Self::Space(id.0),
            Place::Group(id) => Self::Group(id.0),
        }
    }
}

impl Hosting {
    /// The rules where a room is to be. In a space or a group the room is for whoever the place is for,
    /// so nobody chooses.
    pub(super) async fn read(
        state: &AppState,
        place: Option<RoomPlace>,
        asked: Option<Audience>,
    ) -> Result<Self, Refused> {
        let bad = |_| refuse(JoinError::BadAudience);
        let Some(place) = place.map(Place::from) else {
            let policy = state.rules.read().await.map_err(unavailable)?;
            let audience = policy.guest_room(asked).map_err(bad)?;
            return Ok(Self {
                place: None,
                space: None,
                policy,
                audience,
            });
        };
        let policy = match state.rules.read_in(place).await {
            Ok(policy) => policy,
            Err(SettingsError::Space(SpaceError::Refused(NoPlace::NoSuchPlace))) => {
                return Err(refuse(JoinError::CantHost));
            }
            Err(error) => return Err(unavailable(error)),
        };
        let theirs = audience_of(&policy).ok_or_else(|| refuse(JoinError::BadAudience))?;
        let audience = policy.place_room(theirs).map_err(bad)?;
        let tenant = &state.tenant.id;
        let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
        let space = space_of(&mut tx, tenant, place)
            .await
            .map_err(unavailable)?;
        tx.commit().await.map_err(unavailable)?;
        Ok(Self {
            place: Some(place),
            space,
            policy: Arc::new(policy),
            audience,
        })
    }

    /// Checks that a room's games can count in a league: one of the space it's in. A game played in person never does, as
    /// the server doesn't see how it goes.
    pub(super) async fn check_league(
        &self,
        state: &AppState,
        league: Option<Uuid>,
        in_person: bool,
    ) -> Result<(), Refused> {
        let Some(league) = league else {
            return Ok(());
        };
        let space = self.space.filter(|_| !in_person);
        let space = space.ok_or_else(|| refuse(JoinError::NoLeague))?;
        let tenant = &state.tenant.id;
        let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
        let name = leagues::name_of(&mut tx, tenant, space, league).await;
        name.map_err(unavailable)?
            .map(|_| ())
            .ok_or_else(|| refuse(JoinError::NoLeague))
    }

    /// Checks that whoever opens the room may open one there, under this name, and returns the id of
    /// where it goes. A private room goes in their personal space, and a guest has none.
    pub(super) async fn settle(
        &self,
        state: &AppState,
        account: Option<Uuid>,
        intro: &Introduction,
    ) -> Result<Option<Uuid>, Refused> {
        let tenant = &state.tenant.id;
        let Some(account) = account else {
            return match self.place {
                Some(_) => Err(refuse(JoinError::CantHost)),
                None => Ok(None),
            };
        };
        let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
        let Some(place) = self.place else {
            let own = personal_space(&mut tx, tenant, account).await;
            return Ok(own.map_err(unavailable)?.map(|space| space.0));
        };
        let access = access(&mut tx, tenant, account, place).await;
        if !access
            .map_err(unavailable)?
            .is_some_and(|access| access.may(Permission::RunBeside))
        {
            return Err(refuse(JoinError::CantHost));
        }
        let anothers =
            members::is_anothers_name(&mut tx, tenant, place, &intro.name, account).await;
        if anothers.map_err(unavailable)? {
            return Err(refuse(JoinError::NameInSpace));
        }
        Ok(Some(place.id()))
    }
}
