//! What authors write: the files of a pack before it's compiled.
//!
//! ```text
//! my-pack/
//!   pack.yaml            # manifest and phase plan
//!   roles/<role>.yaml    # one file per role, named by the role
//!   setups/<setup>.yaml  # one file per setup
//!   rules/<any>.yaml     # rules beyond one role: presets, game abilities, interactions
//!   modifiers/<id>.yaml  # rule changes someone can add to a whole game
//!   i18n/<language>.ftl  # Fluent text; the base language is complete
//!   art/<image>          # icons and images, each described in the base language
//! ```
//!
//! Every data file may be `.yaml`, `.yml` or `.json`. Fields left out take their defaults, and
//! unknown fields are refused, so a misspelt field is an error instead of being ignored.

use std::collections::BTreeMap;
use std::fmt;
use std::num::NonZeroU8;

use hushfire_engine::id::{ModuleId, Name, PhaseId};
use hushfire_engine::language::information::Policies;
use hushfire_engine::language::rules::{
    AbilityDef, CameraUse, Decls, Override, Preset, PrivateTalk,
};
use hushfire_engine::plan::{Transition, Trigger};
use hushfire_engine::timing::Adjustables;
use hushfire_engine::value::Value;
use semver::{Version, VersionReq};
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

use crate::narrator::NarratorUse;
use crate::pack::{
    Adjustment, ArtName, CategoryId, ContentTag, Language, Licence, PackId, PlayerRange,
    Provenance, Rating, RoleId, SetupId, TeamId,
};

/// `pack.yaml`: what the pack is, and how its game flows.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct ManifestSource {
    /// The pack's identifier.
    pub id: PackId,
    /// Its semantic version.
    #[cfg_attr(feature = "json-schema", schemars(with = "String"))]
    pub version: Version,
    /// Its SPDX licence. Required.
    pub licence: Licence,
    /// Where its content comes from. Required.
    pub provenance: Provenance,
    /// Who it's suitable for.
    pub rating: Rating,
    /// What it contains that people may want to know about. None by default.
    #[serde(default)]
    pub content_tags: Vec<ContentTag>,
    /// The language whose translation is complete.
    pub base_language: Language,
    /// The packs it builds on, with the versions it works with. None by default.
    #[serde(default)]
    #[cfg_attr(feature = "json-schema", schemars(with = "BTreeMap<PackId, String>"))]
    pub dependencies: BTreeMap<PackId, VersionReq>,
    /// Its teams. Roles may also use teams from packs it depends on.
    #[serde(default)]
    pub teams: Vec<TeamId>,
    /// Categories its count tables sort roles into, more finely than by team. None by default,
    /// so each role counts in its team. Roles may also use categories from packs it depends on.
    #[serde(default)]
    pub categories: Vec<CategoryId>,
    /// How screens lay out its table: `circle` (the default), `row`, `cards` or `sides`. A setup can say otherwise.
    #[serde(default)]
    pub table: crate::pack::TableShape,
    /// Its flow.
    pub plan: PlanSource,
    /// Whether its games have a Narrator: `needed` (the default), `optional` or `never`
    /// ([ADR 0070](../../../docs/adr/0070-games-without-a-narrator.md)). A setup can say otherwise.
    #[serde(default)]
    pub narrator: NarratorUse,
    /// Settings for games without a Narrator, by phase and then module, merged over the plan's.
    /// None by default.
    #[serde(default)]
    pub without_narrator: PhaseSettingsSource,
    /// The phases whose timers can change during a game: the module that's timed, the `least` and
    /// `most` seconds, and the `usual` number to suggest
    /// ([ADR 0073](../../../docs/adr/0073-changing-timers.md)). None by default.
    #[serde(default)]
    pub timers: Adjustables,
}

/// Module settings on phases as written, by phase and then module.
pub type PhaseSettingsSource = BTreeMap<PhaseId, BTreeMap<ModuleId, Authored>>;

/// A phase plan as written.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct PlanSource {
    /// The first phase.
    pub start: PhaseId,
    /// Every phase.
    pub phases: Vec<PhaseSource>,
}

/// A phase as written.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct PhaseSource {
    /// The phase's identifier.
    pub id: PhaseId,
    /// The modules that run in it, in order. None by default.
    #[serde(default)]
    pub modules: Vec<ModuleUseSource>,
    /// Its exits, checked in order.
    pub exits: Vec<ExitSource>,
}

/// A module in a phase, as written.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct ModuleUseSource {
    /// The module.
    pub module: ModuleId,
    /// Its settings here. Nothing by default.
    #[serde(default)]
    pub settings: Authored,
}

/// An exit as written: `when` something happens, `then` go somewhere.
///
/// ```yaml
/// exits:
///   - when: { event: { module: vote, name: executed } }
///     then: { to: night }
///   - when: { deadline: day-timer }
///     then: { to: night }
///   - when: advance
///     then: { interrupt: pause }
///   - when: { event: { module: vote, name: team-won } }
///     then: end
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct ExitSource {
    /// What takes it.
    pub when: Trigger,
    /// Where it leads.
    pub then: Transition,
}

/// `roles/<role>.yaml`. The role is named by its file.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct RoleSource {
    /// The team it plays for.
    pub team: TeamId,
    /// The category count tables count it in. Its team by default.
    #[serde(default)]
    pub category: Option<CategoryId>,
    /// Every count change it allows while it's in play, each a map of category to how many more
    /// (or, negative, fewer) of it. None by default.
    #[serde(default)]
    pub adjusts: Vec<Adjustment>,
    /// Whether it asks more of whoever plays it, so it's dealt less often to someone who'd rather have
    /// something simple. False by default.
    #[serde(default)]
    pub complex: bool,
    /// Its icon in `art/`. None by default.
    #[serde(default)]
    pub icon: Option<ArtName>,
    /// Its abilities, in the ability language: written out or from a preset. None by default.
    #[serde(default)]
    pub abilities: Vec<AbilityDef>,
}

/// `rules/<any>.yaml`: the rules that aren't one role's. A pack may split them over several files
/// as it likes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct RulesSource {
    /// Presets the pack's abilities are made from.
    #[serde(default)]
    pub presets: Vec<Preset>,
    /// Abilities the game itself holds, such as what a marker does.
    #[serde(default)]
    pub game_abilities: Vec<AbilityDef>,
    /// Abilities nobody starts with, for others to grant or use.
    #[serde(default)]
    pub abilities: Vec<AbilityDef>,
    /// Changes to abilities while a condition holds.
    #[serde(default)]
    pub overrides: Vec<Override>,
    /// Markers, events, tables and the rest that abilities refer to.
    #[serde(default)]
    pub decls: Decls,
}

/// `setups/<setup>.yaml`. The setup is named by its file.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct SetupSource {
    /// How many players it's for.
    pub players: PlayerRange,
    /// The roles it draws from.
    pub roles: Vec<RoleId>,
    /// How screens order its roles: `listed` (the default) or `by-timing`.
    #[serde(default)]
    pub role_order: crate::pack::RoleOrder,
    /// How screens lay out its table, if that isn't as the pack says.
    #[serde(default)]
    pub table: Option<crate::pack::TableShape>,
    /// Settings for the setup module. Nothing by default.
    #[serde(default)]
    pub settings: Authored,
    /// What it adds to the pack's plan. Nothing by default.
    #[serde(default)]
    pub plan: SetupPlanSource,
    /// The game abilities whose rules it shows. None by default.
    #[serde(default)]
    pub rules: Vec<Name>,
    /// Roles for players who join mid-game, never dealt at the start
    /// ([ADR 0034](../../../docs/adr/0034-drop-in-roles.md)). None by default.
    #[serde(default)]
    pub drop_ins: Vec<RoleId>,
    /// Whether its games have a Narrator, if that isn't as the pack says.
    #[serde(default)]
    pub narrator: Option<NarratorUse>,
    /// How its games decide what players are told where a Narrator would: any allowed answer at
    /// random by default ([ADR 0072](../../../docs/adr/0072-information-policies.md)).
    #[serde(default)]
    pub information: Policies,
    /// The pack's channels it turns on (`true`) or off (`false`)
    /// ([ADR 0090](../../../docs/adr/0090-turning-channels-off.md)). None by default.
    #[serde(default)]
    pub channels: BTreeMap<Name, bool>,
    /// How its players talk in private ([ADR 0095](../../../docs/adr/0095-limits-on-private-talk.md)). No limits by default, and
    /// the Narrator can't read it.
    #[serde(default)]
    pub private_talk: PrivateTalk,
    /// Where its players may have their cameras on in online games
    /// ([ADR 0183](../../../docs/adr/0183-at-the-online-table.md)). Wherever whoever leads the room lets them, by default.
    #[serde(default)]
    pub cameras: CameraUse,
    /// After how many minutes the seat of a player who's gone is offered to whoever waits, in games without a Narrator
    /// ([ADR 0179](../../../docs/adr/0179-when-a-game-without-a-narrator-goes-wrong.md)). Two by default.
    #[serde(default)]
    pub offers_seats_after: Option<NonZeroU8>,
    /// Settings for its games without a Narrator, by phase and then module, merged over the
    /// pack's own such settings. None by default.
    #[serde(default)]
    pub without_narrator: PhaseSettingsSource,
}

/// `modifiers/<id>.yaml`: a rule change for a whole game.
///
/// ```yaml
/// setups: [village-green] # optional: every setup by default
/// excludes: [quick-nights] # optional
/// settings:
///   night:
///     night-order: { least-seconds: 120 }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct ModifierSource {
    /// The setups it's for. Every one by default.
    #[serde(default)]
    pub setups: Vec<SetupId>,
    /// The modifiers it can't be played with. None by default.
    #[serde(default)]
    pub excludes: Vec<Name>,
    /// The settings it changes, by phase and then module.
    pub settings: PhaseSettingsSource,
}

/// What a setup adds to its pack's plan, as written.
///
/// ```yaml
/// plan:
///   phases:
///     - id: vigil
///       exits:
///         - when: advance
///           then: { to: night }
///   exits:
///     day:
///       - when: { event: { module: vote, name: executed } }
///         then: { to: vigil }
///   settings:
///     day:
///       vote: { exile: true }
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct SetupPlanSource {
    /// Phases of the setup's own.
    #[serde(default)]
    pub phases: Vec<PhaseSource>,
    /// Exits added to the pack's phases, by phase.
    #[serde(default)]
    pub exits: BTreeMap<PhaseId, Vec<ExitSource>>,
    /// Exits that replace a pack phase's own, by phase
    /// ([ADR 0038](../../../docs/adr/0038-setups-replace-exits.md)).
    #[serde(default)]
    pub replace_exits: BTreeMap<PhaseId, Vec<ExitSource>>,
    /// Module settings on the pack's phases, by phase and then module, merged over the pack's
    /// ([ADR 0036](../../../docs/adr/0036-setup-phase-settings.md)).
    #[serde(default)]
    pub settings: PhaseSettingsSource,
}

/// An open value, such as module settings, written as plain YAML and read into an engine
/// [`Value`].
///
/// Plain `true` and `false` are yes-or-no values, plain whole numbers are numbers, `null` or
/// `~` is nothing, lists and maps are lists and maps, and any other text must be a [`Name`]. Free
/// text can't appear here: it belongs in the pack's translations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Authored(pub Value);

impl Default for Authored {
    fn default() -> Self {
        Self(Value::Unit)
    }
}

#[cfg(feature = "json-schema")]
impl schemars::JsonSchema for Authored {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Open".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let name = generator.subschema_for::<Name>();
        let inner = generator.subschema_for::<Self>();
        schemars::json_schema!({
            "description": "An open value, such as a module's settings: true, false, a whole number, a name, \
                            nothing, a list or a map.",
            "anyOf": [
                { "type": ["null", "boolean", "integer"] },
                name,
                { "type": "array", "items": inner },
                { "type": "object", "propertyNames": name, "additionalProperties": inner },
            ],
        })
    }
}

impl<'de> Deserialize<'de> for Authored {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(AuthoredVisitor).map(Self)
    }
}

struct AuthoredVisitor;

impl<'de> Visitor<'de> for AuthoredVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("true, false, a whole number, a name, a list or a map")
    }

    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Unit)
    }

    fn visit_bool<E: de::Error>(self, b: bool) -> Result<Value, E> {
        Ok(Value::Bool(b))
    }

    fn visit_i64<E: de::Error>(self, n: i64) -> Result<Value, E> {
        Ok(Value::Int(n))
    }

    fn visit_u64<E: de::Error>(self, n: u64) -> Result<Value, E> {
        i64::try_from(n)
            .map(Value::Int)
            .map_err(|_| E::custom("this number is too large"))
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Value, E> {
        Name::new(text).map(Value::Name).map_err(|_| {
            E::custom(format!(
                "`{text}` isn't a name: names use a-z, 0-9 and single hyphens, such as \
                 `day-timer`; text people read belongs in the pack's translations"
            ))
        })
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(Authored(item)) = seq.next_element()? {
            items.push(item);
        }
        Ok(Value::List(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut entries = BTreeMap::new();
        while let Some(key) = map.next_key::<Name>()? {
            let Authored(value) = map.next_value()?;
            entries.insert(key, value);
        }
        Ok(Value::Map(entries))
    }
}

#[cfg(test)]
mod tests {
    use hushfire_engine::name;

    use super::*;
    use crate::yaml;

    #[test]
    fn authored_values_read_as_engine_values() {
        let Authored(value) =
            yaml::from_str("{first-night: true, length: 300, wake: [wolves, seer], skip: ~}")
                .unwrap();
        assert_eq!(
            value,
            Value::Map(BTreeMap::from([
                (name!("first-night"), Value::Bool(true)),
                (name!("length"), Value::Int(300)),
                (
                    name!("wake"),
                    Value::List(vec![
                        Value::Name(name!("wolves")),
                        Value::Name(name!("seer"))
                    ])
                ),
                (name!("skip"), Value::Unit),
            ]))
        );
    }

    #[test]
    fn free_text_in_an_authored_value_is_refused_where_it_is() {
        let err = yaml::from_str::<Authored>("wake:\n  - wolves\n  - The Seer").unwrap_err();
        assert_eq!(err.location.unwrap().line, 3);
        assert!(err.to_string().contains("`The Seer` isn't a name"), "{err}");
    }

    #[test]
    fn exits_read_the_engine_triggers_and_transitions() {
        let exits: Vec<ExitSource> = yaml::from_str(
            "- when: { event: { module: vote, name: executed } }\n  then: { to: night }\n\
             - when: advance\n  then: resume\n\
             - when: { deadline: day-timer }\n  then: end",
        )
        .unwrap();
        assert_eq!(exits.len(), 3);
        assert_eq!(exits[1].when, Trigger::Advance);
        assert_eq!(exits[1].then, Transition::Resume);
        assert_eq!(exits[2].then, Transition::End);
    }
}
