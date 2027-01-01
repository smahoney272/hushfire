//! The canonical form of a compiled pack ([ADR 0009](../../../docs/adr/0009-pack-format.md)).
//!
//! Everything after the compiler sees only these types: the engine, the server, the database and
//! the wire protocol. Every default is filled in and every reference is resolved, so readers need
//! no knowledge of how the pack was written. The form is public: changing it needs an ADR and a
//! migration, and [`FORMAT`] goes up.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::num::NonZeroU8;

use hushfire_engine::id::{ModuleId, Name, NameError, PhaseId};
use hushfire_engine::language::ast::Ability;
use hushfire_engine::language::check::CheckError;
use hushfire_engine::language::information::Policies;
use hushfire_engine::language::rules::{
    self, AbilityDef, CameraUse, Decls, Override, PrivateTalk, Rules, RulesDef,
};
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, Phase, PhasePlan};
use hushfire_engine::timing::{Adjustables, SECONDS};
use hushfire_engine::value::Value;
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::canonical::Fingerprint;
use crate::modifier::{Modifier, Played, Wish, is_false};
use crate::narrator::{NarratorUse, PhaseSettings, RunBy, set_on};

/// The version of the canonical form this crate writes.
pub const FORMAT: u32 = 10;

macro_rules! pack_name {
    ($(#[$doc:meta])* $ty:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
        #[serde(transparent)]
        pub struct $ty(pub Name);

        impl $ty {
            /// Checks and wraps a name.
            ///
            /// # Errors
            ///
            /// Returns a [`NameError`] if `value` isn't a valid [`Name`].
            pub fn new(value: impl Into<String>) -> Result<Self, NameError> {
                Name::new(value).map(Self)
            }

            /// The name as a string slice.
            #[must_use]
            pub fn as_str(&self) -> &str {
                self.0.as_str()
            }
        }

        impl fmt::Display for $ty {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

pack_name!(
    /// A pack, such as `folk-werewolf`.
    PackId
);
pack_name!(
    /// A role, named by its file in `roles/`, such as `seer`.
    RoleId
);
pack_name!(
    /// A team, such as `village`.
    TeamId
);
pack_name!(
    /// A setup, named by its file in `setups/`, such as `first-game`.
    SetupId
);
pack_name!(
    /// A category that a setup's count tables count roles in, such as `wanderers`. A pack
    /// declares its categories; a role that names none counts in its team.
    CategoryId
);

/// One way a role changes a setup's counts while it's in play, such as one more of one category
/// and one fewer of another. The changes add up to zero.
pub type Adjustment = BTreeMap<CategoryId, i16>;

/// A problem with a value checked as it's read.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Error)]
pub enum FieldError {
    /// Not an SPDX licence expression.
    #[error("`{0}` isn't an SPDX licence expression such as `CC-BY-4.0` or `MIT OR Apache-2.0`")]
    Licence(String),
    /// Not a language tag.
    #[error("`{0}` isn't a language tag such as `en` or `pt-BR`")]
    Language(String),
    /// Not the name of an image in `art/`.
    #[error(
        "`{0}` isn't an image name: use a name such as `seer-icon` and an extension of \
         .svg, .png, .webp or .jpg"
    )]
    Art(String),
    /// Empty, too long or more than one line.
    #[error("this must be one line of 1 to {MAX_LINE} characters")]
    Line,
}

/// An SPDX licence expression, such as `CC-BY-4.0`.
///
/// Which licences an instance accepts is the operator's setting, checked when a pack is
/// installed; the compiler only checks that the expression is valid.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(try_from = "String", into = "String")]
pub struct Licence(String);

impl Licence {
    /// The expression as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether whoever shares something under it can do so under only `accepted` licences, each an SPDX
    /// identifier.
    #[must_use]
    pub fn is_met_by(&self, accepted: &BTreeSet<String>) -> bool {
        spdx::Expression::parse(&self.0)
            .is_ok_and(|asks| asks.evaluate(|one| accepted.contains(&one.license.to_string())))
    }

    /// Whether whoever shares something under it can let others make money with it. One that isn't on the SPDX list
    /// could say anything, so it doesn't count.
    #[must_use]
    pub fn allows_selling(&self) -> bool {
        let sells = |id: String| {
            !["LicenseRef", "DocumentRef", "NCGL"]
                .iter()
                .any(|no| id.starts_with(no))
                && !id.contains("-NC-")
                && !id.contains("Noncommercial")
        };
        spdx::Expression::parse(&self.0)
            .is_ok_and(|asks| asks.evaluate(|one| sells(one.license.to_string())))
    }
}

impl TryFrom<String> for Licence {
    type Error = FieldError;

    fn try_from(value: String) -> Result<Self, FieldError> {
        match spdx::Expression::parse(&value) {
            Ok(_) => Ok(Self(value)),
            Err(_) => Err(FieldError::Licence(value)),
        }
    }
}

impl From<Licence> for String {
    fn from(licence: Licence) -> Self {
        licence.0
    }
}

impl fmt::Display for Licence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A language tag, such as `en` or `pt-BR`. Its translation file is `i18n/<tag>.ftl`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "json-schema", schemars(extend("pattern" = "^[a-z]{2,3}(-[A-Za-z0-9]{1,8})*$")))]
#[serde(try_from = "String", into = "String")]
pub struct Language(String);

impl Language {
    /// Checks and wraps a language tag: a two- or three-letter lower-case language, then any
    /// number of `-` and one to eight letters or digits.
    ///
    /// # Errors
    ///
    /// Returns [`FieldError::Language`] if `value` isn't a language tag.
    pub fn new(value: impl Into<String>) -> Result<Self, FieldError> {
        let value = value.into();
        let mut parts = value.split('-');
        let language = parts.next().unwrap_or_default();
        let valid = (2..=3).contains(&language.len())
            && language.bytes().all(|b| b.is_ascii_lowercase())
            && parts.all(|p| {
                (1..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric())
            });
        if valid {
            Ok(Self(value))
        } else {
            Err(FieldError::Language(value))
        }
    }

    /// The tag as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Language {
    type Error = FieldError;

    fn try_from(value: String) -> Result<Self, FieldError> {
        Self::new(value)
    }
}

impl From<Language> for String {
    fn from(language: Language) -> Self {
        language.0
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The kinds of image a pack may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MediaType {
    /// SVG, preferred: small, sharp and able to follow theme colours.
    #[serde(rename = "image/svg+xml")]
    Svg,
    /// PNG.
    #[serde(rename = "image/png")]
    Png,
    /// WebP.
    #[serde(rename = "image/webp")]
    Webp,
    /// JPEG.
    #[serde(rename = "image/jpeg")]
    Jpeg,
}

impl MediaType {
    /// Its name on the web, such as `image/svg+xml`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Svg => "image/svg+xml",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
            Self::Jpeg => "image/jpeg",
        }
    }
}

/// The name of an image in `art/`, such as `seer.svg`. The part before the extension is a
/// [`Name`], and the base language describes the image in the message `art-<name>`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "json-schema", schemars(extend("pattern" = r"^[a-z0-9]+(-[a-z0-9]+)*\.(svg|png|webp|jpg|jpeg)$")))]
#[serde(try_from = "String", into = "String")]
pub struct ArtName {
    stem: Name,
    media_type: MediaType,
    file: String,
}

impl ArtName {
    /// Checks and wraps an image name.
    ///
    /// # Errors
    ///
    /// Returns [`FieldError::Art`] if `value` isn't a name with an image extension.
    pub fn new(value: impl Into<String>) -> Result<Self, FieldError> {
        let file = value.into();
        let parsed = file.rsplit_once('.').and_then(|(stem, ext)| {
            let media_type = match ext {
                "svg" => MediaType::Svg,
                "png" => MediaType::Png,
                "webp" => MediaType::Webp,
                "jpg" | "jpeg" => MediaType::Jpeg,
                _ => return None,
            };
            Name::new(stem).ok().map(|stem| (stem, media_type))
        });
        match parsed {
            Some((stem, media_type)) => Ok(Self {
                stem,
                media_type,
                file,
            }),
            None => Err(FieldError::Art(file)),
        }
    }

    /// The name before the extension.
    #[must_use]
    pub fn stem(&self) -> &Name {
        &self.stem
    }

    /// What kind of image it is.
    #[must_use]
    pub fn media_type(&self) -> MediaType {
        self.media_type
    }

    /// The file name, extension included.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.file
    }
}

impl TryFrom<String> for ArtName {
    type Error = FieldError;

    fn try_from(value: String) -> Result<Self, FieldError> {
        Self::new(value)
    }
}

impl From<ArtName> for String {
    fn from(art: ArtName) -> Self {
        art.file
    }
}

impl fmt::Display for ArtName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.file)
    }
}

/// The longest a [`Line`] may be, in characters.
pub const MAX_LINE: usize = 200;

/// One line of metadata, such as a source's title. Never shown in a game or kept in its log.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "json-schema", schemars(extend("minLength" = 1, "maxLength" = MAX_LINE)))]
#[serde(try_from = "String", into = "String")]
pub struct Line(String);

impl Line {
    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Line {
    type Error = FieldError;

    fn try_from(value: String) -> Result<Self, FieldError> {
        let length = value.chars().count();
        if (1..=MAX_LINE).contains(&length) && !value.contains(['\n', '\r']) {
            Ok(Self(value))
        } else {
            Err(FieldError::Line)
        }
    }
}

impl From<Line> for String {
    fn from(line: Line) -> Self {
        line.0
    }
}

/// Who a pack is suitable for. Spaces offer only packs rated for their audience.
///
/// The list is a draft until the safety section of the design settles it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Rating {
    /// Suitable for everyone.
    Everyone,
    /// Suitable for teenagers and adults.
    Teen,
    /// For adults only.
    Adult,
}

/// Content a pack contains that some people want to know about before they play. A short fixed
/// list, checked at review.
///
/// The list is a draft until the safety section of the design settles it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ContentTag {
    /// Characters are killed, in words.
    Death,
    /// Violence described in some detail.
    Violence,
    /// Horror themes or imagery.
    Horror,
    /// Alcohol or drugs.
    AlcoholAndDrugs,
    /// Swearing or crude language.
    StrongLanguage,
    /// Romantic themes.
    Romance,
    /// Real-world religious themes.
    Religion,
}

/// Where a pack's content comes from, as the [content policy](../../../CONTENT_POLICY.md) asks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Provenance {
    /// Written for this pack.
    Original,
    /// Adapted from someone else's work.
    Adapted(Adaptation),
}

/// The work a pack adapts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Adaptation {
    /// The original's title.
    pub title: Line,
    /// Its author or publisher.
    pub author: Line,
    /// Where to find it.
    pub url: Line,
    /// The licence it was published under.
    pub licence: Licence,
}

/// How many players a setup is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct PlayerRange {
    /// The fewest.
    pub min: u16,
    /// The most.
    pub max: u16,
}

/// A role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Role {
    /// The team it plays for. Defined in this pack or one it depends on.
    pub team: TeamId,
    /// The category count tables count it in: one the pack or a dependency declares, or its team.
    pub category: CategoryId,
    /// Every count change it allows while it's in play. With one, that change always applies;
    /// with several, the Narrator or the seeded random source picks one when the roles are dealt.
    pub adjusts: Vec<Adjustment>,
    /// Whether it asks more of whoever plays it. Dealing at random gives it less often to someone who'd
    /// rather have something simple ([ADR 0082](../../../docs/adr/0082-preferences-in-the-deal.md)).
    #[serde(default, skip_serializing_if = "is_false")]
    pub complex: bool,
    /// Its icon in `art/`. Without one, players see a fallback made from its name and team.
    pub icon: Option<ArtName>,
    /// Its abilities, by identifier, in [`PackRules::abilities`].
    pub abilities: Vec<Name>,
}

/// What the pack's abilities do, checked and with every preset expanded.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct PackRules {
    /// Every ability, in order of identifier.
    pub abilities: Vec<Ability>,
    /// The abilities the game itself holds.
    pub game_abilities: Vec<Name>,
    /// Changes to abilities while a condition holds.
    pub overrides: Vec<Override>,
    /// Markers, events, tables and the rest that abilities refer to.
    pub decls: Decls,
    /// The pack's scripts, by name, as they're written.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scripts: BTreeMap<Name, String>,
}

/// A setup: who can play and which roles it draws from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Setup {
    /// How many players it's for.
    pub players: PlayerRange,
    /// The roles it draws from, in this pack or one it depends on, in the order the setup lists
    /// them.
    pub roles: Vec<RoleId>,
    /// How screens such as the role sheet order its roles within a team or category.
    #[serde(default, skip_serializing_if = "RoleOrder::is_listed")]
    pub role_order: RoleOrder,
    /// How screens lay out its table: its own, or the pack's.
    #[serde(default, skip_serializing_if = "TableShape::is_circle")]
    pub table: TableShape,
    /// Settings for the setup module, such as count tables.
    pub settings: Value,
    /// What it adds to the pack's plan for its games
    /// ([ADR 0031](../../../docs/adr/0031-setups-add-to-the-plan.md)).
    #[serde(default, skip_serializing_if = "SetupPlan::is_empty")]
    pub plan: SetupPlan,
    /// The game abilities whose rules its games show, each worded by its `rule-<id>` message.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Name>,
    /// Roles the Narrator can give a player who joins mid-game, in the order the setup lists
    /// them. None is dealt at the start
    /// ([ADR 0034](../../../docs/adr/0034-drop-in-roles.md)).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drop_ins: Vec<RoleId>,
    /// Whether its games have a Narrator, if that isn't as the pack says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narrator: Option<NarratorUse>,
    /// How its games decide what players are told where a Narrator would
    /// ([ADR 0072](../../../docs/adr/0072-information-policies.md)).
    #[serde(default, skip_serializing_if = "Policies::is_default")]
    pub information: Policies,
    /// The channels it turns on or off, where that isn't as the pack has them
    /// ([ADR 0090](../../../docs/adr/0090-turning-channels-off.md)).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub channels: BTreeMap<Name, bool>,
    /// How its players talk in private ([ADR 0095](../../../docs/adr/0095-limits-on-private-talk.md)).
    #[serde(default, skip_serializing_if = "is_usual")]
    pub private_talk: PrivateTalk,
    /// Where its players may have their cameras on in online games
    /// ([ADR 0183](../../../docs/adr/0183-at-the-online-table.md)). Wherever whoever leads the room lets them, by default.
    #[serde(default, skip_serializing_if = "is_anywhere")]
    pub cameras: CameraUse,
    /// After how many minutes the seat of a player who's gone is offered to whoever waits, in games without a Narrator
    /// ([ADR 0179](../../../docs/adr/0179-when-a-game-without-a-narrator-goes-wrong.md)). Two by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offers_seats_after: Option<NonZeroU8>,
    /// Settings for its games without a Narrator, merged over the pack's own such settings.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub without_narrator: PhaseSettings,
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde calls it with a reference"
)]
fn is_usual(talk: &PrivateTalk) -> bool {
    *talk == PrivateTalk::default()
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde calls it with a reference"
)]
fn is_anywhere(cameras: &CameraUse) -> bool {
    *cameras == CameraUse::default()
}

/// What a setup adds to its pack's plan.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct SetupPlan {
    /// Phases of the setup's own, after the pack's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phases: Vec<Phase>,
    /// Exits added to the pack's phases, by phase, tried before the pack's own.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub exits: BTreeMap<PhaseId, Vec<Exit>>,
    /// Exits that replace a pack phase's own, by phase
    /// ([ADR 0038](../../../docs/adr/0038-setups-replace-exits.md)). A phase's exits are added to
    /// or replaced, never both.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub replace_exits: BTreeMap<PhaseId, Vec<Exit>>,
    /// Module settings on the pack's phases, by phase and then module, merged over the pack's
    /// ([ADR 0036](../../../docs/adr/0036-setup-phase-settings.md)).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub settings: PhaseSettings,
}

impl SetupPlan {
    /// Whether it adds nothing, which the canonical form leaves out.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.phases.is_empty()
            && self.exits.is_empty()
            && self.replace_exits.is_empty()
            && self.settings.is_empty()
    }

    /// The pack's plan with these additions.
    #[must_use]
    pub fn applied_to(&self, plan: &PhasePlan) -> PhasePlan {
        let mut plan = plan.clone();
        for phase in &mut plan.phases {
            if let Some(exits) = self.replace_exits.get(&phase.id) {
                phase.exits.clone_from(exits);
            }
            if let Some(exits) = self.exits.get(&phase.id) {
                phase.exits.splice(0..0, exits.iter().cloned());
            }
        }
        set_on(&mut plan, &self.settings);
        plan.phases.extend(self.phases.iter().cloned());
        plan
    }
}

/// How screens such as the role sheet order a setup's roles within a team or category. The
/// night order is shown on its own either way.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum RoleOrder {
    /// In the order the setup lists them.
    #[default]
    Listed,
    /// By when they act: those that wake on the first night, in the night order, then those that
    /// wake only on later nights, then the rest in the setup's order.
    ByTiming,
}

impl RoleOrder {
    /// Whether it's the default, which the canonical form leaves out.
    #[must_use]
    pub fn is_listed(&self) -> bool {
        *self == Self::Listed
    }
}

/// How a game's table is laid out on screen. It's only how the seats are drawn: who sits next to whom is
/// the same in each.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum TableShape {
    /// Round a circle, where seating matters.
    #[default]
    Circle,
    /// In a row.
    Row,
    /// A grid of cards, where seating doesn't matter.
    Cards,
    /// Two sides facing each other, down one and back up the other.
    Sides,
}

impl TableShape {
    /// Whether it's the default, which the canonical form leaves out.
    #[must_use]
    pub fn is_circle(&self) -> bool {
        *self == Self::Circle
    }
}

/// A dependency, pinned to the exact pack it was compiled against.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct PinnedDependency {
    /// The versions the author allows.
    pub requires: VersionReq,
    /// The newest installed version that matched.
    pub version: Version,
    /// That version's fingerprint.
    pub fingerprint: Fingerprint,
}

/// An image, stored apart from the canonical JSON and named by its hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct ArtFile {
    /// What kind of image it is.
    pub media_type: MediaType,
    /// Its size in bytes.
    pub size: u64,
    /// The SHA-256 of its bytes, in lower-case hex.
    pub sha256: String,
}

/// A compiled pack in its canonical form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct CompiledPack {
    /// The version of the canonical form, [`FORMAT`].
    pub format: u32,
    /// The pack.
    pub id: PackId,
    /// Its version.
    pub version: Version,
    /// Its licence.
    pub licence: Licence,
    /// Where its content comes from.
    pub provenance: Provenance,
    /// Who it's suitable for.
    pub rating: Rating,
    /// What it contains that people may want to know about.
    pub content_tags: BTreeSet<ContentTag>,
    /// The language whose translation is complete.
    pub base_language: Language,
    /// The packs it builds on.
    pub dependencies: BTreeMap<PackId, PinnedDependency>,
    /// Its teams, in the order the pack lists them.
    pub teams: Vec<TeamId>,
    /// The categories it declares for its roles, if it sorts them more finely than by team, in the
    /// order the pack lists them.
    pub categories: Vec<CategoryId>,
    /// Its roles.
    pub roles: BTreeMap<RoleId, Role>,
    /// What its abilities do.
    pub rules: PackRules,
    /// Its setups.
    pub setups: BTreeMap<SetupId, Setup>,
    /// The rule changes a game can be started with, by identifier.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub modifiers: BTreeMap<Name, Modifier>,
    /// Its flow, checked.
    pub plan: PhasePlan,
    /// Whether its games have a Narrator, unless a setup says otherwise.
    #[serde(default, skip_serializing_if = "NarratorUse::is_needed")]
    pub narrator: NarratorUse,
    /// Settings for games without a Narrator, by phase and then module, merged over the plan's
    /// ([ADR 0070](../../../docs/adr/0070-games-without-a-narrator.md)).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub without_narrator: PhaseSettings,
    /// The phases whose timers can change during a game, and how far
    /// ([ADR 0073](../../../docs/adr/0073-changing-timers.md)).
    #[serde(default, skip_serializing_if = "Adjustables::is_empty")]
    pub timers: Adjustables,
    /// The modules its plan uses.
    pub modules: BTreeSet<ModuleId>,
    /// Its text: for each language, each Fluent message by identifier, as Fluent source.
    pub text: BTreeMap<Language, BTreeMap<String, String>>,
    /// Its images, by name.
    pub art: BTreeMap<ArtName, ArtFile>,
}

impl CompiledPack {
    /// The plan a game of one of its setups plays: the pack's, with what the setup adds. `None`
    /// if there's no such setup.
    #[must_use]
    pub fn plan_for(&self, setup: &SetupId) -> Option<PhasePlan> {
        self.setups
            .get(setup)
            .map(|setup| setup.plan.applied_to(&self.plan))
    }

    /// The plan a game of one of its setups plays, run by a Narrator or by the rules, and with its
    /// modifiers. `None` if there's no such setup. Modifiers the pack doesn't have change nothing:
    /// [`takes`](Self::takes) refuses them.
    #[must_use]
    pub fn plan_played(&self, setup: &SetupId, played: &Played) -> Option<PhasePlan> {
        let mut plan = self.plan_for(setup)?;
        if played.by == RunBy::Rules {
            set_on(&mut plan, &self.without_narrator);
            set_on(&mut plan, &self.setups.get(setup)?.without_narrator);
        }
        for modifier in self.chosen(played) {
            set_on(&mut plan, &modifier.settings);
        }
        Some(plan)
    }

    fn chosen<'p>(&'p self, played: &'p Played) -> impl Iterator<Item = &'p Modifier> {
        let known = played.modifiers.iter();
        known.filter_map(|id| self.modifiers.get(id))
    }

    /// Whether one of its setups can be played with all of these modifiers together.
    #[must_use]
    pub fn takes(&self, setup: &SetupId, modifiers: &BTreeSet<Name>) -> bool {
        modifiers.iter().all(|id| {
            let Some(modifier) = self.modifiers.get(id) else {
                return false;
            };
            modifier.is_for(setup)
                && modifiers.iter().all(|other| {
                    let with = self.modifiers.get(other);
                    with.is_some_and(|with| other == id || !modifier.excludes(id, other, with))
                })
        })
    }

    /// The teams one of its setups deals, in the pack's order.
    #[must_use]
    pub fn teams_in(&self, setup: &SetupId) -> Vec<TeamId> {
        let roles = self.setups.get(setup).map(|s| s.roles.as_slice());
        let dealt = roles.unwrap_or_default().iter();
        let dealt: BTreeSet<_> = dealt
            .filter_map(|id| Some(&self.roles.get(id)?.team))
            .collect();
        let teams = self.teams.iter().filter(|team| dealt.contains(team));
        teams.cloned().collect()
    }

    /// The roles in one of its setups that someone with this wish would rather not have.
    #[must_use]
    pub fn unwished(&self, setup: &SetupId, wish: &Wish) -> BTreeSet<RoleId> {
        let roles = self.setups.get(setup).map(|s| s.roles.as_slice());
        let against = |id: &&RoleId| {
            let role = self.roles.get(*id);
            role.is_some_and(|r| (wish.simple && r.complex) || wish.avoids.contains(&r.team))
        };
        let roles = roles.unwrap_or_default().iter();
        roles.filter(against).cloned().collect()
    }

    /// The modifiers a game of one of its setups can have, by identifier.
    pub fn modifiers_for(&self, setup: &SetupId) -> impl Iterator<Item = (&Name, &Modifier)> {
        self.modifiers.iter().filter(|(_, m)| m.is_for(setup))
    }

    /// The phases whose timing one of its setups or a game's modifiers set, rather than playing with
    /// the pack's.
    #[must_use]
    pub fn timed_by(&self, setup: &SetupId, played: &Played) -> BTreeSet<PhaseId> {
        let Some(setup) = self.setups.get(setup) else {
            return BTreeSet::new();
        };
        let without = (played.by == RunBy::Rules).then_some(&setup.without_narrator);
        let own = [Some(&setup.plan.settings), without].into_iter().flatten();
        let given: Vec<_> = own
            .chain(self.chosen(played).map(|m| &m.settings))
            .collect();
        let sets = |phase: &PhaseId, module: &ModuleId| {
            given.iter().any(|settings| {
                let own = settings.get(phase).and_then(|modules| modules.get(module));
                own.is_some_and(|own| own.get(&SECONDS).is_some())
            })
        };
        let timers = self.timers.iter();
        timers
            .filter(|(phase, timer)| sets(phase, &timer.module))
            .map(|(phase, _)| phase.clone())
            .collect()
    }

    /// Whether games of one of its setups have a Narrator. `None` if there's no such setup.
    #[must_use]
    pub fn narrator_for(&self, setup: &SetupId) -> Option<NarratorUse> {
        let setup = self.setups.get(setup)?;
        Some(setup.narrator.unwrap_or(self.narrator))
    }

    /// The rules a game of this pack runs on. A seat with a role has its team and category as
    /// facets.
    ///
    /// # Errors
    ///
    /// Returns every [`CheckError`] found. A pack the compiler wrote has none.
    pub fn rules(&self) -> Result<Rules, Vec<CheckError>> {
        Rules::compile(RulesDef {
            roles: rule_roles(&self.roles),
            abilities: self
                .rules
                .abilities
                .iter()
                .cloned()
                .map(|ability| AbilityDef::Ability(Box::new(ability)))
                .collect(),
            game_abilities: self.rules.game_abilities.clone(),
            presets: Vec::new(),
            overrides: self.rules.overrides.clone(),
            decls: self.rules.decls.clone(),
            scripts: self.rules.scripts.clone(),
        })
    }
}

/// Roles as the ability language knows them.
pub(crate) fn rule_roles(roles: &BTreeMap<RoleId, Role>) -> BTreeMap<Name, rules::Role> {
    roles
        .iter()
        .map(|(id, role)| {
            let team = Value::Name(role.team.0.clone());
            let category = Value::Name(role.category.0.clone());
            let role = rules::Role {
                facets: BTreeMap::from([(name!("team"), team), (name!("category"), category)]),
                abilities: role.abilities.clone(),
            };
            (id.0.clone(), role)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_licence_against_selling_is_told_from_one_that_isnt() {
        let sells = |text: &str| Licence::try_from(text.to_owned()).unwrap().allows_selling();
        for yes in ["CC-BY-SA-4.0", "MIT", "NCSA", "CC-BY-NC-4.0 OR MIT"] {
            assert!(sells(yes), "{yes}");
        }
        for no in [
            "CC-BY-NC-4.0",
            "CC-BY-NC-SA-4.0",
            "PolyForm-Noncommercial-1.0.0",
            "NCGL-UK-2.0",
            "CC-BY-NC-4.0 AND MIT",
            "LicenseRef-ours",
        ] {
            assert!(!sells(no), "{no}");
        }
    }

    #[test]
    fn licences_must_be_spdx_expressions() {
        assert!(Licence::try_from("CC-BY-4.0".to_owned()).is_ok());
        assert!(Licence::try_from("MIT OR Apache-2.0".to_owned()).is_ok());
        assert_eq!(
            Licence::try_from("my own licence".to_owned()),
            Err(FieldError::Licence("my own licence".into()))
        );
    }

    #[test]
    fn language_tags_are_checked() {
        for good in ["en", "pt-BR", "fil", "zh-Hant-TW"] {
            assert!(Language::new(good).is_ok(), "{good}");
        }
        for bad in ["", "e", "EN", "english", "en_GB", "en-", "en-toolongpart"] {
            assert!(Language::new(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn art_names_need_a_name_and_an_image_extension() {
        let art = ArtName::new("seer-icon.svg").unwrap();
        assert_eq!(art.stem().as_str(), "seer-icon");
        assert_eq!(art.media_type(), MediaType::Svg);
        for bad in ["seer", "Seer.svg", "seer.gif", ".svg", "../seer.svg"] {
            assert!(ArtName::new(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn lines_are_one_short_line() {
        assert!(Line::try_from("A title".to_owned()).is_ok());
        assert!(Line::try_from(String::new()).is_err());
        assert!(Line::try_from("two\nlines".to_owned()).is_err());
        assert!(Line::try_from("x".repeat(MAX_LINE + 1)).is_err());
    }
}
