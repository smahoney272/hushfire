//! The events the language raises, and who sees each.
//!
//! They're published as [`Event::Module`](crate::event::Event::Module) under
//! [`ABILITIES`], so a host module declares them with [`declared`]. Pack events raised with
//! `emit` are added from the pack's declarations.

use crate::event::Event;
use crate::id::{ModuleId, Name, SeatId};
use crate::module::EventDecl;
use crate::name;
use crate::value::Value;
use crate::visibility::{Visibility, VisibilityClass};

use super::rules::Rules;

/// The module name language events are published under.
pub const ABILITIES: ModuleId = ModuleId(name!("abilities"));

/// A kill was attempted. Truth viewers only.
pub const KILL_ATTEMPT: Name = name!("kill-attempt");
/// A seat died. Truth viewers only: modules decide what the table is told. Its `cause` is what the
/// ability that killed it says, or [`EXECUTION`].
pub const DEATH: Name = name!("death");
/// A seat's death was told to the table: at its release point, at an execution, or by the
/// Narrator. Its `victim` is the seat. The language never raises it: the module that announces the
/// death raises it with [`death_told`], so an ability can act when its holder **learns** it died,
/// rather than when it died ([ADR 0040]). Truth viewers only: the table learns of the death from
/// the announcement itself.
///
/// [ADR 0040]: ../../../../docs/adr/0040-shown-alive-and-hidden-deaths.md
pub const DEATH_TOLD: Name = name!("death-told");
/// The `cause` of a death by the table's vote.
pub const EXECUTION: Name = name!("execution");
/// A seat came back to life. Truth viewers only.
pub const REVIVED: Name = name!("revived");
/// A seat visited another. Truth viewers only.
pub const VISIT: Name = name!("visit");
/// An ability declared its targets, before resolving. Truth viewers only.
pub const ACTION_DECLARED: Name = name!("action-declared");
/// An ability finished, with its health. Truth viewers only.
pub const ABILITY_RESOLVED: Name = name!("ability-resolved");
/// A seat's facets changed through `become` or `swap`. Truth viewers only.
pub const ROLE_CHANGED: Name = name!("role-changed");
/// A marker was added or removed. Truth viewers only.
pub const MARKED: Name = name!("marked");
/// An ability copy was given or taken away. Truth viewers only.
pub const GRANTED: Name = name!("granted");
/// Cards moved face down. Seen by the seats whose zones were involved.
pub const CARD_MOVED: Name = name!("card-moved");
/// Cards moved face up. Public.
pub const CARD_SHOWN: Name = name!("card-shown");
/// A channel opened, closed or changed. Seen by its members.
pub const CHANNEL_CHANGED: Name = name!("channel-changed");
/// A module operation was invoked. Truth viewers only; the module publishes its own results.
pub const CALL: Name = name!("call");
/// A result was declared. Truth viewers only; the end check announces it.
pub const RESULT: Name = name!("result");
/// A chain of abilities ran out of budget and was stopped. Truth viewers only: telling
/// players could reveal roles ([ADR 0007](../../../../docs/adr/0007-ability-language.md)).
pub const CHAIN_STOPPED: Name = name!("chain-stopped");

/// A pack's script failed, and the ability used its `otherwise`. Truth viewers only, like
/// [`CHAIN_STOPPED`]. Its data is the `script`, the `line` and `why`.
pub const SCRIPT_FAILED: Name = name!("script-failed");

/// Every language event and its visibility.
pub const CORE: [(Name, VisibilityClass); 17] = [
    (KILL_ATTEMPT, VisibilityClass::TruthOnly),
    (DEATH, VisibilityClass::TruthOnly),
    (DEATH_TOLD, VisibilityClass::TruthOnly),
    (REVIVED, VisibilityClass::TruthOnly),
    (VISIT, VisibilityClass::TruthOnly),
    (ACTION_DECLARED, VisibilityClass::TruthOnly),
    (ABILITY_RESOLVED, VisibilityClass::TruthOnly),
    (ROLE_CHANGED, VisibilityClass::TruthOnly),
    (MARKED, VisibilityClass::TruthOnly),
    (GRANTED, VisibilityClass::TruthOnly),
    (CARD_MOVED, VisibilityClass::Seats),
    (CARD_SHOWN, VisibilityClass::Public),
    (CHANNEL_CHANGED, VisibilityClass::Seats),
    (CALL, VisibilityClass::TruthOnly),
    (RESULT, VisibilityClass::TruthOnly),
    (CHAIN_STOPPED, VisibilityClass::TruthOnly),
    (SCRIPT_FAILED, VisibilityClass::TruthOnly),
];

/// The [`DEATH_TOLD`] event for `victim`, which a module raises as it announces the death, and
/// then lets abilities hear.
#[must_use]
pub fn death_told(victim: SeatId) -> Event {
    Event::Module {
        module: ABILITIES,
        name: DEATH_TOLD,
        data: Value::Map([(name!("victim"), Value::Seat(victim))].into()),
        visibility: Visibility::TruthOnly,
    }
}

/// Whether `name` is one of the language's own events.
#[must_use]
pub fn is_core(name: &Name) -> bool {
    CORE.iter().any(|(n, _)| n == name)
}

/// Every event a module hosting these rules publishes under [`ABILITIES`], for its
/// [`Module::events`](crate::module::Module::events).
#[must_use]
pub fn declared(rules: &Rules) -> Vec<EventDecl> {
    CORE.iter()
        .map(|(name, class)| EventDecl::new(name.clone(), *class))
        .chain(
            rules
                .decls()
                .events
                .iter()
                .map(|(name, class)| EventDecl::new(name.clone(), *class)),
        )
        .collect()
}

/// The class a language or pack event was declared with.
pub(crate) fn class_of(rules: &Rules, name: &Name) -> Option<VisibilityClass> {
    CORE.iter()
        .find(|(n, _)| n == name)
        .map(|(_, c)| *c)
        .or_else(|| rules.decls().events.get(name).copied())
}
