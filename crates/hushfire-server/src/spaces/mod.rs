//! Spaces and groups, and what each person may do in them
//! ([ADR 0055](../../../../docs/adr/0055-spaces-and-groups-in-the-database.md)).
//!
//! Places form a chain: the instance, then a space, then a group
//! ([ADR 0017](../../../../docs/adr/0017-scope-chain.md)). A role is given at one place and reaches
//! everything below it. A feature reads someone's [`Access`] to a place with [`store::access`] and asks
//! it whether they [`may`](Access::may) do something. It never looks at a role itself.
//!
//! This says what someone's roles let them do. Whether it's safe, by age or a block, is the policy
//! engine's to say ([ADR 0029](../../../../docs/adr/0029-one-policy-engine.md)), by the rules of the place
//! from [`settings`].

pub mod custom;
mod custom_routes;
pub mod discord_roles;
mod group_routes;
pub mod groups;
mod keeping;
pub mod leagues;
pub mod members;
pub(crate) mod noted;
pub mod ownerless;
mod packs;
pub mod protocol;
mod reports;
pub mod routes;
pub mod settings;
pub mod store;
pub mod younger;

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use self::custom::{Can, CustomRole};
use crate::moderation::{Role, Scope};
use crate::safety::{Level, UnknownValue};

/// A space's id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpaceId(pub Uuid);

/// A group's id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(pub Uuid);

/// A place below the instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Place {
    /// A space.
    Space(SpaceId),
    /// A group within one.
    Group(GroupId),
}

impl Place {
    /// Its id, which no other place has.
    #[must_use]
    pub const fn id(self) -> Uuid {
        match self {
            Self::Space(SpaceId(id)) | Self::Group(GroupId(id)) => id,
        }
    }

    /// Its level in the chain.
    #[must_use]
    pub const fn level(self) -> Level {
        match self {
            Self::Space(_) => Level::Space,
            Self::Group(_) => Level::Group,
        }
    }
}

impl Place {
    /// The space or group a scope is, unless it's a room or the instance.
    #[must_use]
    pub fn of(scope: &Scope) -> Option<Self> {
        match scope {
            Scope::Space(id) => id.parse().ok().map(|id| Self::Space(SpaceId(id))),
            Scope::Group(id) => id.parse().ok().map(|id| Self::Group(GroupId(id))),
            Scope::Room(_) | Scope::Instance => None,
        }
    }
}

impl From<Place> for Scope {
    fn from(place: Place) -> Self {
        let id = place.id().to_string();
        match place {
            Place::Space(_) => Self::Space(id),
            Place::Group(_) => Self::Group(id),
        }
    }
}

/// How people get into a group. Everyone in it is in its space first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Joining {
    /// Anyone in the space sees it and can join.
    Open,
    /// By its link. Only the people in it know it's there, with whoever has a role in the space.
    ByLink,
}

impl Joining {
    /// As it's stored.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::ByLink => "by-link",
        }
    }

    /// Reads a stored one.
    ///
    /// # Errors
    ///
    /// Returns [`UnknownValue`] if it isn't one.
    pub fn parse(stored: &str) -> Result<Self, UnknownValue> {
        [Self::Open, Self::ByLink]
            .into_iter()
            .find(|joining| joining.as_str() == stored)
            .ok_or_else(|| UnknownValue(stored.to_owned()))
    }
}

/// A role someone has in a space or a group. Being a member isn't one: it's what they all have, and it
/// doesn't reach the groups below.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum SpaceRole {
    /// Answers for the place. A space always keeps one while anyone could take over.
    Owner,
    /// Runs it with them.
    Admin,
    /// Deals with reports and behaviour.
    Moderator,
    /// Runs games, and the space says that it trusts them to. It's given in a space and never in a group.
    TrustedNarrator,
    /// Runs games.
    Narrator,
}

impl SpaceRole {
    /// Every role.
    pub const ALL: [Self; 5] = [
        Self::Owner,
        Self::Admin,
        Self::Moderator,
        Self::TrustedNarrator,
        Self::Narrator,
    ];

    /// As it's stored.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Admin => "admin",
            Self::Moderator => "moderator",
            Self::TrustedNarrator => "trusted-narrator",
            Self::Narrator => "narrator",
        }
    }

    /// Reads a stored role.
    ///
    /// # Errors
    ///
    /// Returns [`UnknownValue`] if it isn't one.
    pub fn parse(stored: &str) -> Result<Self, UnknownValue> {
        Self::ALL
            .into_iter()
            .find(|role| role.as_str() == stored)
            .ok_or_else(|| UnknownValue(stored.to_owned()))
    }

    /// Whether it takes an adult: whoever moderates a space reads its reports of abuse.
    #[must_use]
    pub const fn for_adults(self) -> bool {
        self.allows(Permission::Moderate)
    }

    /// What it lets someone do where it was given, and everywhere below.
    const fn allows(self, permission: Permission) -> bool {
        match self {
            Self::Owner => true,
            Self::Admin => !matches!(permission, Permission::Delete | Permission::ChangeRoles),
            Self::Moderator => matches!(permission, Permission::TakePart | Permission::Moderate),
            Self::TrustedNarrator | Self::Narrator => permission.is_being_there(),
        }
    }

    /// Whether someone with this role can give another, or take it away.
    const fn gives(self, other: Self) -> bool {
        match self {
            Self::Owner => true,
            Self::Admin => matches!(
                other,
                Self::Moderator | Self::TrustedNarrator | Self::Narrator
            ),
            Self::Moderator | Self::TrustedNarrator | Self::Narrator => false,
        }
    }

    /// The same for a role the space made. An admin can give what a moderator and a Narrator can do between them.
    fn gives_custom(self, other: &CustomRole) -> bool {
        match self {
            Self::Owner => true,
            Self::Admin => {
                let theirs =
                    |can: &Can| matches!(can, Can::RunGames | Can::RunBeside | Can::Moderate);
                other.can.iter().all(theirs)
            }
            Self::Moderator | Self::TrustedNarrator | Self::Narrator => false,
        }
    }
}

impl fmt::Display for SpaceRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Something a person can be allowed to do in a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Permission {
    /// See what's for members, and join games.
    TakePart,
    /// Open games there and run them.
    RunGames,
    /// Open games there, and run them beside someone who may run them alone.
    RunBeside,
    /// Deal with its reports, and act on people's behaviour.
    Moderate,
    /// Let people in, and take them out.
    ManageMembers,
    /// Change its settings and its name.
    ChangeSettings,
    /// Add groups to a space.
    AddGroups,
    /// Add game packs to a space.
    AddPacks,
    /// Read its part of the audit log.
    ReadLog,
    /// Make a space's own roles, and choose what every role in it is called.
    ChangeRoles,
    /// Delete it.
    Delete,
}

impl Permission {
    /// Every permission.
    pub const ALL: [Self; 11] = [
        Self::TakePart,
        Self::RunGames,
        Self::RunBeside,
        Self::Moderate,
        Self::ManageMembers,
        Self::ChangeSettings,
        Self::AddGroups,
        Self::AddPacks,
        Self::ReadLog,
        Self::ChangeRoles,
        Self::Delete,
    ];

    /// Whether it means being there, which a ban from the place or anywhere above stops.
    const fn is_being_there(self) -> bool {
        matches!(self, Self::TakePart | Self::RunGames | Self::RunBeside)
    }

    /// Whether a role in the instance's team allows it in every space and group. The team can deal with
    /// trouble anywhere. It doesn't get to join in, or to run someone's community for them.
    const fn is_the_teams(self, role: Role) -> bool {
        match role {
            Role::Operator => matches!(self, Self::Moderate | Self::ReadLog | Self::Delete),
            Role::Moderator => matches!(self, Self::Moderate),
            Role::Auditor => matches!(self, Self::ReadLog),
            Role::Narrator | Role::Admin => false,
        }
    }
}

/// What someone has at one place.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Held {
    /// Whether they're a member.
    pub member: bool,
    /// Their built-in roles.
    pub roles: BTreeSet<SpaceRole>,
    /// Their roles that the space made.
    pub custom: BTreeSet<CustomRole>,
}

impl Held {
    fn allows(&self, permission: Permission) -> bool {
        self.roles.iter().any(|role| role.allows(permission))
            || self.custom.iter().any(|role| role.allows(permission))
    }
}

/// What kind of place it is, with what someone has there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum At {
    /// Their own personal space, or someone else's.
    Personal {
        /// Whether it's theirs.
        own: bool,
    },
    /// A space.
    Space(Held),
    /// A group.
    Group {
        /// What they have in the space it's in.
        space: Held,
        /// What they have in the group.
        group: Held,
    },
}

/// Why an adult is kept out of a teens-only space ([ADR 0062](../../../../docs/adr/0062-teens-only-spaces.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeptOut {
    /// They haven't been vetted, or not as the rules ask.
    NotVetted,
    /// They could help run it, and nobody has given them a role in the space that does anything.
    NoRole,
}

/// Everything that decides what someone may do in one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Access {
    /// What they have there.
    pub at: At,
    /// Their role in the instance's team. Someone banned from the instance has none.
    pub team: Option<Role>,
    /// The highest level of this chain they're banned from.
    pub banned: Option<Level>,
    /// Why a teens-only space isn't open to them, if it isn't. They have nothing there until it is.
    pub kept_out: Option<KeptOut>,
    /// Whether the place's reports are kept from them as one of the instance's team.
    pub not_their_reports: bool,
}

impl Access {
    /// What they have that counts here: a ban stops the roles given where it applies, and below.
    fn counts(&self) -> impl Iterator<Item = &Held> {
        let (space, group) = match &self.at {
            At::Personal { .. } => (None, None),
            At::Space(space) => (Some(space), None),
            At::Group { space, group } => (Some(space), Some(group)),
        };
        let banned = self.banned;
        let kept_out = self.kept_out.is_some();
        [(space, Level::Space), (group, Level::Group)]
            .into_iter()
            .filter(move |(_, level)| !kept_out && banned.is_none_or(|banned| banned > *level))
            .filter_map(|(held, _)| held)
    }

    /// The built-in roles that count here.
    fn roles(&self) -> impl Iterator<Item = SpaceRole> {
        self.counts().flat_map(|held| held.roles.iter().copied())
    }

    /// Whether they may do something here.
    #[must_use]
    pub fn may(&self, permission: Permission) -> bool {
        if self.banned == Some(Level::Instance) {
            return false;
        }
        let possible = match (&self.at, permission) {
            // Everyone has one, and nobody else is ever in it.
            (
                At::Personal { .. },
                Permission::ManageMembers
                | Permission::AddGroups
                | Permission::AddPacks
                | Permission::ChangeRoles
                | Permission::Delete,
            )
            // A space's roles and packs are its groups' too.
            | (
                At::Group { .. },
                Permission::AddGroups | Permission::AddPacks | Permission::ChangeRoles,
            ) => false,
            _ => self.banned.is_none() || !permission.is_being_there(),
        };
        if !possible {
            return false;
        }
        let member = match &self.at {
            At::Personal { own: true } if self.banned.is_none() => return true,
            At::Personal { .. } => false,
            At::Space(held) | At::Group { group: held, .. } => held.member,
        };
        let teams = !(self.not_their_reports && permission == Permission::Moderate);
        (member && self.kept_out.is_none() && permission == Permission::TakePart)
            || (teams && self.team.is_some_and(|role| permission.is_the_teams(role)))
            || self.counts().any(|held| held.allows(permission))
    }

    /// Whether they may give someone a role here, or take it away.
    #[must_use]
    pub fn may_give(&self, role: SpaceRole) -> bool {
        let here = !(role == SpaceRole::TrustedNarrator && matches!(self.at, At::Group { .. }));
        here && self.roles().any(|mine| mine.gives(role))
    }

    /// Whether the space says that it trusts them to run its games.
    #[must_use]
    pub fn trusted(&self) -> bool {
        self.roles().any(|role| role == SpaceRole::TrustedNarrator)
    }

    /// The same for a role the space made.
    #[must_use]
    pub fn may_give_custom(&self, role: &CustomRole) -> bool {
        self.roles().any(|mine| mine.gives_custom(role))
    }

    /// Whether they may take away everything someone has here.
    #[must_use]
    pub fn may_take(&self, held: &Held) -> bool {
        held.roles.iter().all(|role| self.may_give(*role))
            && held.custom.iter().all(|role| self.may_give_custom(role))
    }

    /// Whether a role of theirs reaches every group below, so they can see them all.
    #[must_use]
    pub fn reaches_groups(&self) -> bool {
        self.banned.is_none() && self.counts().any(|held| held.allows(Permission::TakePart))
    }

    /// The role the audit log has them in for something they were [allowed](Self::may) to do.
    #[must_use]
    pub fn acted_as(&self, permission: Permission) -> Role {
        self.own_role(permission)
            .or(self.team)
            .unwrap_or(Role::Admin)
    }

    /// The same, if a role they have here lets them, and not only one in the instance's team.
    #[must_use]
    pub fn own_role(&self, permission: Permission) -> Option<Role> {
        if let Some(role) = self.roles().find(|role| role.allows(permission)) {
            return Some(match role {
                SpaceRole::Moderator => Role::Moderator,
                SpaceRole::TrustedNarrator | SpaceRole::Narrator => Role::Narrator,
                SpaceRole::Owner | SpaceRole::Admin => Role::Admin,
            });
        }
        // The log names the kind of work, since a role a space made can be changed or deleted.
        let custom = self.counts().any(|held| held.allows(permission));
        custom.then_some(match permission {
            Permission::Moderate => Role::Moderator,
            Permission::TakePart | Permission::RunGames | Permission::RunBeside => Role::Narrator,
            _ => Role::Admin,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Permission::{
        AddGroups, AddPacks, ChangeRoles, ChangeSettings, Delete, ManageMembers, Moderate, ReadLog,
        RunBeside, RunGames, TakePart,
    };

    fn held(roles: &[SpaceRole]) -> Held {
        Held {
            member: true,
            roles: roles.iter().copied().collect(),
            custom: BTreeSet::new(),
        }
    }

    fn custom(can: &[Can]) -> CustomRole {
        CustomRole {
            id: Uuid::nil(),
            can: can.iter().copied().collect(),
        }
    }

    /// Every role a space could make.
    fn every_custom() -> Vec<CustomRole> {
        (0..128_u8)
            .map(|bits| {
                let chosen = Can::ALL.into_iter().enumerate();
                let chosen = chosen.filter(|(i, _)| bits & (1 << i) != 0);
                custom(&chosen.map(|(_, can)| can).collect::<Vec<_>>())
            })
            .collect()
    }

    /// Someone with only this role, and nothing built in.
    fn with(role: &CustomRole) -> Held {
        Held {
            custom: [role.clone()].into(),
            ..held(&[])
        }
    }

    fn access(at: At) -> Access {
        Access {
            at,
            team: None,
            banned: None,
            kept_out: None,
            not_their_reports: false,
        }
    }

    fn allowed(access: &Access) -> Vec<Permission> {
        let all = Permission::ALL.into_iter();
        all.filter(|permission| access.may(*permission)).collect()
    }

    /// Every set of roles.
    fn role_sets() -> Vec<Vec<SpaceRole>> {
        (0..32_u8)
            .map(|bits| {
                let chosen = SpaceRole::ALL.into_iter().enumerate();
                chosen
                    .filter(|(i, _)| bits & (1 << i) != 0)
                    .map(|(_, role)| role)
                    .collect()
            })
            .collect()
    }

    /// Every way to stand in a space and one of its groups, with any role in the team and any ban.
    fn every_access() -> Vec<Access> {
        let mut places = vec![At::Personal { own: true }, At::Personal { own: false }];
        let mut stands = vec![Held::default()];
        stands.extend(role_sets().iter().map(|roles| held(roles)));
        for space in &stands {
            places.push(At::Space(space.clone()));
            for group in &stands {
                places.push(At::Group {
                    space: space.clone(),
                    group: group.clone(),
                });
            }
        }
        let teams = [
            None,
            Some(Role::Operator),
            Some(Role::Moderator),
            Some(Role::Auditor),
        ];
        let bans = [
            None,
            Some(Level::Instance),
            Some(Level::Space),
            Some(Level::Group),
        ];
        let mut all = Vec::new();
        for at in places {
            for team in teams {
                for banned in bans {
                    let at = at.clone();
                    all.push(Access {
                        at,
                        team,
                        banned,
                        kept_out: None,
                        not_their_reports: false,
                    });
                }
            }
        }
        all
    }

    #[test]
    fn each_role_allows_what_the_design_says() {
        let admin = [
            TakePart,
            RunGames,
            RunBeside,
            Moderate,
            ManageMembers,
            ChangeSettings,
            AddGroups,
            AddPacks,
            ReadLog,
        ];
        let owner = Permission::ALL;
        let table: [(&[SpaceRole], &[Permission]); 6] = [
            (&[], &[TakePart]),
            (&[SpaceRole::Narrator], &[TakePart, RunGames, RunBeside]),
            (
                &[SpaceRole::TrustedNarrator],
                &[TakePart, RunGames, RunBeside],
            ),
            (&[SpaceRole::Moderator], &[TakePart, Moderate]),
            (&[SpaceRole::Admin], &admin),
            (&[SpaceRole::Owner], &owner),
        ];
        for (roles, expected) in table {
            assert_eq!(allowed(&access(At::Space(held(roles)))), expected);
            // A role in the group alone does the same there, but a group has no groups or roles of its own.
            let in_group: Vec<_> = expected
                .iter()
                .filter(|p| !matches!(p, AddGroups | AddPacks | ChangeRoles))
                .collect();
            let group = At::Group {
                space: held(&[]),
                group: held(roles),
            };
            assert_eq!(allowed(&access(group)).iter().collect::<Vec<_>>(), in_group);
        }
        let stranger = access(At::Space(Held::default()));
        assert_eq!(allowed(&stranger), []);
    }

    #[test]
    fn roles_reach_the_groups_below_but_being_a_member_doesnt() {
        for roles in role_sets() {
            let at_space = access(At::Space(held(&roles)));
            let below = access(At::Group {
                space: held(&roles),
                group: Held::default(),
            });
            for permission in Permission::ALL {
                let reaches = match permission {
                    AddGroups | AddPacks | ChangeRoles => false,
                    TakePart => !roles.is_empty(),
                    _ => at_space.may(permission),
                };
                assert_eq!(below.may(permission), reaches, "{roles:?} {permission:?}");
            }
            assert_eq!(at_space.reaches_groups(), below.may(TakePart));
        }
    }

    #[test]
    fn the_instances_team_deals_with_trouble_and_doesnt_join_in() {
        let expected: [(Role, &[Permission]); 3] = [
            (Role::Operator, &[Moderate, ReadLog, Delete]),
            (Role::Moderator, &[Moderate]),
            (Role::Auditor, &[ReadLog]),
        ];
        for (role, permissions) in expected {
            let mut outside = access(At::Space(Held::default()));
            outside.team = Some(role);
            assert_eq!(allowed(&outside), permissions);
            assert!(!SpaceRole::ALL.into_iter().any(|r| outside.may_give(r)));
        }
    }

    #[test]
    fn a_personal_space_is_its_accounts_alone() {
        let own = access(At::Personal { own: true });
        assert_eq!(
            allowed(&own),
            [
                TakePart,
                RunGames,
                RunBeside,
                Moderate,
                ChangeSettings,
                ReadLog
            ]
        );
        assert_eq!(allowed(&access(At::Personal { own: false })), []);
        assert!(!own.may_give(SpaceRole::Narrator));
    }

    #[test]
    fn a_ban_never_adds_anything_and_stops_what_was_given_there_and_below() {
        for unbanned in every_access().iter().filter(|a| a.banned.is_none()) {
            for level in [Level::Instance, Level::Space, Level::Group] {
                let banned = Access {
                    banned: Some(level),
                    ..unbanned.clone()
                };
                for permission in Permission::ALL {
                    assert!(!banned.may(permission) || unbanned.may(permission));
                }
                assert!(!banned.may(TakePart) && !banned.may(RunGames));
                assert!(level != Level::Instance || allowed(&banned).is_empty());
                if level <= Level::Space {
                    assert!(!SpaceRole::ALL.into_iter().any(|r| banned.may_give(r)));
                }
            }
        }
        // A space's admin still looks after a group that banned them.
        let admin = Access {
            banned: Some(Level::Group),
            ..access(At::Group {
                space: held(&[SpaceRole::Admin]),
                group: Held::default(),
            })
        };
        assert!(admin.may(Moderate) && !admin.may(TakePart));
    }

    #[test]
    fn another_role_never_takes_anything_away() {
        for before in every_access() {
            for role in SpaceRole::ALL {
                let mut after = before.clone();
                match &mut after.at {
                    At::Personal { .. } => continue,
                    At::Space(held) | At::Group { group: held, .. } => held.roles.insert(role),
                };
                for permission in Permission::ALL {
                    assert!(after.may(permission) || !before.may(permission));
                }
            }
        }
    }

    #[test]
    fn nobody_gives_a_role_that_does_more_than_theirs() {
        for access in every_access() {
            for role in SpaceRole::ALL.into_iter().filter(|r| access.may_give(*r)) {
                let group = matches!(access.at, At::Group { .. });
                for permission in Permission::ALL {
                    let given = role.allows(permission)
                        && !(group && matches!(permission, AddGroups | AddPacks | ChangeRoles));
                    let able = access.may(permission)
                        // Banned from being in the group they still look after.
                        || (access.banned == Some(Level::Group) && permission.is_being_there());
                    assert!(!given || able, "{access:?} {role} {permission:?}");
                }
            }
        }
        let admin = access(At::Space(held(&[SpaceRole::Admin])));
        assert!(!admin.may_give(SpaceRole::Admin) && !admin.may_give(SpaceRole::Owner));
        assert!(admin.may_give(SpaceRole::Moderator));
        assert!(admin.may_give(SpaceRole::TrustedNarrator));
    }

    #[test]
    fn only_a_space_trusts_a_narrator_and_its_groups_know() {
        let trusted = held(&[SpaceRole::TrustedNarrator]);
        let below = |space, group| access(At::Group { space, group });
        assert!(access(At::Space(trusted.clone())).trusted());
        assert!(below(trusted, Held::default()).trusted());
        let owner = below(held(&[SpaceRole::Owner]), Held::default());
        assert!(!owner.trusted() && !owner.may_give(SpaceRole::TrustedNarrator));
        assert!(owner.may_give(SpaceRole::Narrator));
    }

    #[test]
    fn a_role_a_space_made_allows_what_it_says_and_nothing_more() {
        for role in every_custom() {
            let mut expected: Vec<_> = role.can.iter().map(|can| can.permission()).collect();
            expected.insert(0, TakePart);
            // Whoever runs games can help to run one too.
            if expected.contains(&RunGames) && !expected.contains(&RunBeside) {
                expected.push(RunBeside);
            }
            expected.sort_unstable();
            let at_space = access(At::Space(with(&role)));
            assert_eq!(allowed(&at_space), expected);
            assert!(!SpaceRole::ALL.into_iter().any(|r| at_space.may_give(r)));
            assert!(!at_space.may_give_custom(&role));
            // It reaches the groups below, unless it's only a label.
            let below = access(At::Group {
                space: with(&role),
                group: Held::default(),
            });
            for permission in Permission::ALL {
                let reaches =
                    !matches!(permission, AddGroups | AddPacks) && role.allows(permission);
                assert_eq!(below.may(permission), reaches, "{role:?} {permission:?}");
            }
            assert_eq!(at_space.reaches_groups(), !role.can.is_empty());
            // A ban stops it as it stops any other.
            let banned = Access {
                banned: Some(Level::Space),
                ..at_space
            };
            assert_eq!(allowed(&banned), []);
        }
    }

    #[test]
    fn whoever_gives_a_role_a_space_made_could_do_it_all_themselves() {
        for access in every_access() {
            for role in every_custom() {
                if !access.may_give_custom(&role) {
                    continue;
                }
                for can in &role.can {
                    let permission = can.permission();
                    let able = access.may(permission)
                        || (matches!(access.at, At::Group { .. })
                            && matches!(permission, AddGroups | AddPacks))
                        || (access.banned == Some(Level::Group) && permission.is_being_there());
                    assert!(able, "{access:?} {role:?}");
                }
            }
        }
        let admin = access(At::Space(held(&[SpaceRole::Admin])));
        assert!(admin.may_give_custom(&custom(&[Can::RunGames, Can::Moderate])));
        for can in [
            Can::ManageMembers,
            Can::ChangeSettings,
            Can::AddPacks,
            Can::ReadLog,
        ] {
            assert!(!admin.may_give_custom(&custom(&[can])));
            // Nor can an admin take out someone with one.
            assert!(!admin.may_take(&with(&custom(&[can]))));
        }
    }

    #[test]
    fn only_running_games_doesnt_take_an_adult() {
        for role in every_custom() {
            let runs = |can: &Can| matches!(can, Can::RunGames | Can::RunBeside);
            let games = role.can.iter().all(runs);
            assert_eq!(role.for_adults(), !games, "{role:?}");
        }
    }

    #[test]
    fn stored_values_read_back() {
        for joining in [Joining::Open, Joining::ByLink] {
            assert_eq!(Joining::parse(joining.as_str()), Ok(joining));
        }
        assert!(Joining::parse("by-force").is_err());
        for can in Can::ALL {
            assert_eq!(Can::parse(can.as_str()), Ok(can));
        }
        assert!(Can::parse("delete").is_err());
        for role in SpaceRole::ALL {
            assert_eq!(SpaceRole::parse(role.as_str()), Ok(role));
        }
        assert!(SpaceRole::parse("king").is_err());
    }
}
