//! The rules a game's abilities are written against: roles, abilities, presets, overrides and
//! declarations. [`RulesDef`] is what a pack writes; [`Rules`] is the checked, expanded form
//! the interpreter runs.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};

use crate::id::{Name, PhaseId};
use crate::value::Value;
use crate::visibility::VisibilityClass;

use super::ast::{Ability, Arg, Cond, Limit, Set, Step};
use super::check::{self, CheckError, Report};
use super::information::{Policies, Policy};
use super::script::Scripts;

/// A role: its facets and the abilities its holder has.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Role {
    /// Facets a seat with this role starts with, such as `team` and `type`.
    #[serde(default)]
    pub facets: BTreeMap<Name, Value>,
    /// The abilities it holds, by identifier.
    #[serde(default)]
    pub abilities: Vec<Name>,
}

/// Where an ability comes from: written out, or a preset with arguments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum AbilityDef {
    /// Written out.
    Ability(Box<Ability>),
    /// Construct `preset`: a named macro, expanded when the rules compile.
    Preset {
        /// The ability's identifier.
        id: Name,
        /// The preset.
        preset: Name,
        /// Its arguments.
        #[serde(default)]
        args: BTreeMap<Name, Arg>,
    },
}

impl AbilityDef {
    /// The ability's identifier.
    #[must_use]
    pub fn id(&self) -> &Name {
        match self {
            Self::Ability(ability) => &ability.id,
            Self::Preset { id, .. } => id,
        }
    }
}

/// Construct `preset`: a named ability template with typed parameters. Every catalog pattern
/// becomes one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Preset {
    /// The preset's name.
    pub name: Name,
    /// Its parameters, with their kinds and defaults.
    #[serde(default)]
    pub params: BTreeMap<Name, Param>,
    /// The template. Its `id` is replaced by the using ability's.
    pub template: Ability,
}

/// A preset parameter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Param {
    /// What kind of argument it takes.
    pub kind: ParamKind,
    /// Used when no argument is given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Arg>,
}

/// The kind of a preset parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum ParamKind {
    /// A value.
    Expr,
    /// A set.
    Set,
    /// A condition.
    Cond,
    /// Steps.
    Steps,
}

impl ParamKind {
    pub(crate) fn of(arg: &Arg) -> Self {
        match arg {
            Arg::Expr(_) => Self::Expr,
            Arg::Set(_) => Self::Set,
            Arg::Cond(_) => Self::Cond,
            Arg::Steps(_) => Self::Steps,
        }
    }
}

/// Construct `override`: a pack-level patch to one ability while a condition holds, such as
/// when two particular roles are both in play.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Override {
    /// The ability patched.
    pub ability: Name,
    /// When the patch applies, checked each time the ability runs.
    pub when: Cond,
    /// What changes.
    pub patch: Patch,
}

/// What an [`Override`] replaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Patch {
    /// The body.
    Body(Vec<Step>),
    /// The guard.
    Guard(Cond),
    /// The use limit.
    Limit(Limit),
}

impl Patch {
    pub(crate) fn apply(&self, ability: &mut Ability) {
        match self {
            Self::Body(body) => ability.body.clone_from(body),
            Self::Guard(guard) => ability.guard = Some(guard.clone()),
            Self::Limit(limit) => ability.options.limit = Some(limit.clone()),
        }
    }
}

/// A marker kind.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct MarkerDecl {
    /// Whether it moves with the role or stays with the player when roles change hands.
    #[serde(default)]
    pub scope: StateScope,
    /// Whether adding it again adds a stack rather than replacing it.
    #[serde(default)]
    pub stacks: bool,
}

/// Who owns a piece of state when roles change hands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum StateScope {
    /// It stays with the player.
    #[default]
    Player,
    /// It moves with the role.
    Role,
}

/// How a query combines the contributions of statics.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Combine {
    /// The highest layer's contribution wins.
    #[default]
    Last,
    /// The largest number.
    Max,
    /// The smallest number.
    Min,
    /// The base plus every contribution.
    Sum,
    /// True only if the base and every contribution are true.
    All,
    /// True if the base or any contribution is true.
    Any,
}

/// A derived value statics contribute to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct QueryDecl {
    /// How contributions combine.
    #[serde(default)]
    pub combine: Combine,
    /// The value with no contributions.
    pub base: Value,
}

/// A falsifier: how to make a false value for a fact. One of the five additions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Falsifier {
    /// Another number in a range.
    Number {
        /// The smallest.
        min: i64,
        /// The largest.
        max: i64,
    },
    /// Another seat.
    Seat,
    /// The other boolean.
    Bool,
    /// Another of these values.
    OneOf(Vec<Value>),
    /// Another role.
    Role,
}

/// A declared table, looked up by keys.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Table {
    /// The rows.
    pub rows: Vec<TableRow>,
    /// The value when no row matches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub otherwise: Option<Value>,
}

/// A row of a [`Table`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct TableRow {
    /// The keys.
    pub keys: Vec<Value>,
    /// The value.
    pub value: Value,
}

/// A declared relation between seats, through one of their facets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Relation {
    /// The facet compared, such as `team`.
    pub facet: Name,
    /// Pairs of facet values that are related. Pairs work both ways.
    pub pairs: BTreeSet<(Name, Name)>,
    /// Whether equal values are related.
    #[serde(default)]
    pub reflexive: bool,
}

/// A declared channel ([ADR 0016](../../../../docs/adr/0016-pack-defined-channels.md),
/// [ADR 0063](../../../../docs/adr/0063-text-chat.md)). Its Narrator reads and writes in every
/// channel, and only its members are told it's there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ChannelDecl {
    /// Who's in it, by what they've been shown.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub who: Vec<Who>,
    /// More members, by the rules' truth, re-read whenever the channel is used. Abilities add and
    /// remove members too.
    #[serde(default = "nobody", skip_serializing_if = "is_nobody")]
    pub members: Set,
    /// Which members can write. All of them by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub write: Option<Vec<Who>>,
    /// When they can.
    #[serde(default, skip_serializing_if = "is_always")]
    pub when: When,
    /// Whether members don't see who wrote what. The Narrator does.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub anonymous: bool,
    /// Whether each member has a line of their own with the Narrator, which no other member sees.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
    /// Whether it's one place, side rooms, or whispers between neighbours.
    #[serde(default, skip_serializing_if = "is_default")]
    pub kind: ChannelKind,
    /// How whispers go, if that's what it is.
    #[serde(default, skip_serializing_if = "is_default")]
    pub whispering: Whispering,
    /// Whether it starts turned off, until a setup or a Narrator turns it on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

/// How a channel's whispers go.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Whispering {
    /// Whether they go past a neighbour who can't be in it now, such as a dead player, to the next who
    /// can.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub past_others: bool,
    /// Whether the table isn't told who is whispering to whom.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unnoticed: bool,
}

/// How a setup's players talk to each other in private, in side rooms and whispers
/// ([ADR 0095](../../../../docs/adr/0095-limits-on-private-talk.md)). By default there are no limits, and the Narrator
/// can't read any of it. Players are told of all of it before the game starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct PrivateTalk {
    /// The most talks in side rooms each player can have in a day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_rooms_a_day: Option<NonZeroU16>,
    /// The most seconds a talk in a side room lasts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_room_seconds: Option<NonZeroU16>,
    /// Whether there's none while a vote is open.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_while_voting: bool,
    /// Whether the Narrator reads it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub narrator_reads: bool,
}

/// Where players may have their cameras on in a setup's online games
/// ([ADR 0183](../../../../docs/adr/0183-at-the-online-table.md)). It allows less than whoever leads a room can choose, never
/// more, and doesn't stop someone who has been let sign. Players are told of it before the game starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct CameraUse {
    /// Whether they're off in the square.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_in_square: bool,
    /// Whether they're off in side rooms.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_in_side_rooms: bool,
    /// Whether everyone's pause while the Narrator talks to any player in private, so those players can talk aloud.
    /// Otherwise a player whose camera is on writes instead.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub paused_for_private_talk: bool,
}

/// A declared player state, beside living and dead
/// ([ADR 0081](../../../../docs/adr/0081-player-states.md)). The table always knows who is in one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct StateDecl {
    /// What a player in it can't do.
    pub withholds: BTreeSet<Capability>,
}

/// Something a player can usually do, which a state can take away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Capability {
    /// Writing in the game's channels. A line of their own with the Narrator always stays open.
    Write,
    /// Voting.
    Vote,
    /// Nominating someone.
    Nominate,
    /// Being nominated.
    BeNominated,
    /// Hearing what other players say, seeing their cameras and reading what they write, in online games. The
    /// Narrator still reaches them.
    Hear,
    /// Having any effect with their abilities. They're still woken, so the night doesn't show whose
    /// were stopped.
    Abilities,
}

/// Some of the seats, by what players have been shown. A seat isn't in its team's channel before it's
/// told its team, and a death the table hasn't been told of changes nobody's channels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Who {
    /// Every seat. A channel with everyone in it can be read by people without a seat too.
    Everyone,
    /// Seats the table sees as alive.
    TheLiving,
    /// Seats the table sees as dead.
    TheDead,
    /// Seats on this team that have been told they are.
    Team(Name),
    /// Seats with this role that have been told they have it.
    Role(Name),
}

/// When a channel's members can write in it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum When {
    /// All game.
    #[default]
    Always,
    /// Whenever it isn't night.
    Day,
    /// At night.
    Night,
    /// In these phases.
    Phases(Vec<PhaseId>),
}

impl Default for ChannelDecl {
    fn default() -> Self {
        Self {
            who: Vec::new(),
            members: nobody(),
            write: None,
            when: When::Always,
            anonymous: false,
            private: false,
            kind: ChannelKind::Shared,
            whispering: Whispering::default(),
            off: false,
        }
    }
}

/// What sort of place a channel is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ChannelKind {
    /// One place its members share.
    #[default]
    Shared,
    /// Rooms that players start and go into. Only those in one read what's written there
    /// ([ADR 0091](../../../../docs/adr/0091-side-rooms.md)).
    SideRooms,
    /// What players whisper to the player on either side of them. Only the two of them read it
    /// ([ADR 0093](../../../../docs/adr/0093-whispers.md)).
    Whispers,
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

const fn nobody() -> Set {
    Set::Of(Vec::new())
}

fn is_nobody(set: &Set) -> bool {
    *set == nobody()
}

fn is_always(when: &When) -> bool {
    *when == When::Always
}

/// Words of players' own that everyone reads once the table is told of a death, in online games
/// ([ADR 0186](../../../../docs/adr/0186-wills-and-deafening.md)).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct WillsDecl {
    /// Who can keep a will.
    pub who: Vec<Who>,
    /// Who can leave a note on those they kill. Nobody by default.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Who>,
    /// Who can write a will to be found in place of another's. An ability says whose, with the marker `will-forged`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forgeries: Vec<Who>,
}

/// What a pack declares besides abilities.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Decls {
    /// Marker kinds. Undeclared kinds stay with the player and don't stack.
    #[serde(default)]
    pub markers: BTreeMap<Name, MarkerDecl>,
    /// Pack events raised with `emit`, and who sees them.
    #[serde(default)]
    pub events: BTreeMap<Name, VisibilityClass>,
    /// Derived values statics contribute to.
    #[serde(default)]
    pub queries: BTreeMap<Name, QueryDecl>,
    /// Falsifiers by fact name.
    #[serde(default)]
    pub falsifiers: BTreeMap<Name, Falsifier>,
    /// Tables.
    #[serde(default)]
    pub tables: BTreeMap<Name, Table>,
    /// Relations.
    #[serde(default)]
    pub relations: BTreeMap<Name, Relation>,
    /// Channels.
    #[serde(default)]
    pub channels: BTreeMap<Name, ChannelDecl>,
    /// Player states.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub states: BTreeMap<Name, StateDecl>,
    /// What players leave to be read once they're dead. Nothing by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wills: Option<WillsDecl>,
    /// The information policies that suit an ability, the usual one first. All of them suit an
    /// ability that isn't listed.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub policies: BTreeMap<Name, Vec<Policy>>,
}

/// Rules as a pack writes them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct RulesDef {
    /// Roles, by name.
    #[serde(default)]
    pub roles: BTreeMap<Name, Role>,
    /// Abilities, written out or from presets.
    #[serde(default)]
    pub abilities: Vec<AbilityDef>,
    /// Abilities the game itself holds, by identifier.
    #[serde(default)]
    pub game_abilities: Vec<Name>,
    /// Presets.
    #[serde(default)]
    pub presets: Vec<Preset>,
    /// Overrides.
    #[serde(default)]
    pub overrides: Vec<Override>,
    /// Declarations.
    #[serde(default)]
    pub decls: Decls,
    /// Scripts, by name: what each file in `scripts/` holds.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scripts: BTreeMap<Name, String>,
}

/// Checked rules, with every preset expanded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rules {
    pub(crate) roles: BTreeMap<Name, Role>,
    pub(crate) abilities: BTreeMap<Name, Ability>,
    pub(crate) game_abilities: Vec<Name>,
    pub(crate) overrides: Vec<Override>,
    pub(crate) decls: Decls,
    pub(crate) policies: Policies,
    scripts: Scripts,
    channels: BTreeMap<Name, bool>,
    private_talk: PrivateTalk,
    cameras: CameraUse,
    report: Report,
}

impl Rules {
    /// Expands presets and runs every load-time check.
    ///
    /// # Errors
    ///
    /// Returns every [`CheckError`] found.
    pub fn compile(def: RulesDef) -> Result<Self, Vec<CheckError>> {
        let (abilities, scripts, report) = check::compile(&def)?;
        Ok(Self {
            roles: def.roles,
            abilities,
            game_abilities: def.game_abilities,
            overrides: def.overrides,
            decls: def.decls,
            policies: Policies::default(),
            scripts,
            channels: BTreeMap::new(),
            private_talk: PrivateTalk::default(),
            cameras: CameraUse::default(),
            report,
        })
    }

    /// The rules with a setup's information policies.
    #[must_use]
    pub fn with_policies(self, policies: Policies) -> Self {
        Self { policies, ..self }
    }

    /// The rules with the channels a setup turns on or off
    /// ([ADR 0090](../../../../docs/adr/0090-turning-channels-off.md)).
    #[must_use]
    pub fn with_channels(self, channels: BTreeMap<Name, bool>) -> Self {
        Self { channels, ..self }
    }

    /// The rules with how a setup's players talk in private.
    #[must_use]
    pub fn with_private_talk(self, private_talk: PrivateTalk) -> Self {
        Self {
            private_talk,
            ..self
        }
    }

    /// How players talk in private.
    #[must_use]
    pub fn private_talk(&self) -> PrivateTalk {
        self.private_talk
    }

    /// The rules with where a setup's players may have their cameras on.
    #[must_use]
    pub fn with_cameras(self, cameras: CameraUse) -> Self {
        Self { cameras, ..self }
    }

    /// Where players may have their cameras on.
    #[must_use]
    pub fn cameras(&self) -> CameraUse {
        self.cameras
    }

    /// Whether the setup turns a channel on or off, if it says.
    #[must_use]
    pub fn turns(&self, channel: &Name) -> Option<bool> {
        self.channels.get(channel).copied()
    }

    /// The policy an ability's open answers use: the setup's if it suits the ability, and
    /// otherwise the ability's usual one.
    #[must_use]
    pub fn policy_for(&self, ability: &Name) -> Policy {
        let chosen = self.policies.abilities.get(ability).copied();
        let chosen = chosen.unwrap_or(self.policies.policy);
        match self.policies_for(ability) {
            suited @ [usual, ..] if !suited.contains(&chosen) => *usual,
            _ => chosen,
        }
    }

    /// The policies that suit an ability, the usual one first.
    #[must_use]
    pub fn policies_for(&self, ability: &Name) -> &[Policy] {
        match self.decls.policies.get(ability).map(Vec::as_slice) {
            None | Some([]) => &Policy::ALL,
            Some(suited) => suited,
        }
    }

    /// What the load-time checks found that isn't an error, such as trigger cycles.
    #[must_use]
    pub fn report(&self) -> &Report {
        &self.report
    }

    /// An expanded ability.
    #[must_use]
    pub fn ability(&self, id: &Name) -> Option<&Ability> {
        self.abilities.get(id)
    }

    /// An ability as each override would leave it, the ability as written first.
    #[must_use]
    pub fn versions(&self, id: &Name) -> Vec<Ability> {
        let Some(written) = self.abilities.get(id) else {
            return Vec::new();
        };
        let patched = self.overrides.iter().filter(|o| o.ability == *id).map(|o| {
            let mut ability = written.clone();
            o.patch.apply(&mut ability);
            ability
        });
        std::iter::once(written.clone()).chain(patched).collect()
    }

    /// The abilities a role's holder has, expanded.
    pub fn held_by(&self, role: &Name) -> impl Iterator<Item = &Ability> {
        let ids = self.roles.get(role).map_or(&[][..], |r| &r.abilities);
        ids.iter().filter_map(|id| self.abilities.get(id))
    }

    /// Whether the game itself holds an ability: one of its `game-abilities`.
    #[must_use]
    pub fn held_by_game(&self, id: &Name) -> bool {
        self.game_abilities.contains(id)
    }

    /// Every expanded ability.
    pub fn abilities(&self) -> impl Iterator<Item = &Ability> {
        self.abilities.values()
    }

    /// A role.
    #[must_use]
    pub fn role(&self, name: &Name) -> Option<&Role> {
        self.roles.get(name)
    }

    /// The scripts.
    #[must_use]
    pub fn scripts(&self) -> &Scripts {
        &self.scripts
    }

    /// The declarations.
    #[must_use]
    pub fn decls(&self) -> &Decls {
        &self.decls
    }

    pub(crate) fn marker(&self, kind: &Name) -> MarkerDecl {
        self.decls.markers.get(kind).cloned().unwrap_or_default()
    }
}
