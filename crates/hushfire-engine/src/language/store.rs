//! Where the language keeps its state: facts in the truth layer, so the log, replay and
//! projections need nothing new. Each write is a [`TruthSet`](crate::event::Event::TruthSet)
//! of a whole fact, which truth viewers alone see.
//!
//! | Fact            | On         | Holds                                                    |
//! | --------------- | ---------- | -------------------------------------------------------- |
//! | `markers`       | seat, game | markers: kind, owner, value, stacks, expiry, scope       |
//! | `granted`       | seat       | ability copies: ability, source, expiry, context, owed   |
//! | `first-nights`  | seat       | roles the seat is owed a first night as                  |
//! | `presented`     | seat       | presentations: facet, shown value, audience, layer       |
//! | `vars`          | seat, game | player and game variables                                |
//! | `role-vars`     | seat       | variables that move with the role                        |
//! | `ability-vars`  | seat, game | variables and use counts per ability                     |
//! | `team-vars`     | game       | variables per team                                       |
//! | `zones`         | seat, game | cards and tokens per zone                                |
//! | `channels`      | game       | channel state                                            |
//! | `deferred`      | game       | `after` bodies waiting to run                            |
//! | `reveals`       | game       | standing views and what they last showed                 |
//! | `memo`          | game       | remembered decisions                                     |
//! | `hidden-death`  | seat       | a death the table wasn't told of: its cause and `victim` |
//! | `lied-to`       | seat       | `true` while what its abilities learn is false           |
//! | `when`          | game       | the last value of each `when` condition                  |

use std::collections::BTreeMap;

use crate::event::Event;
use crate::id::{Fact, Name, PhaseId, SeatId};
use crate::layers::Subject;
use crate::name;
use crate::state::GameState;
use crate::value::Value;

use super::ast::{Until, Victim};
use super::rules::{Capability, Rules};

pub(crate) const ROLE: Name = name!("role");
pub(crate) const ALIVE: Name = name!("alive");
pub(crate) const TEAM: Name = name!("team");
pub(crate) const MARKERS: Name = name!("markers");
/// The seat fact listing a seat's granted copies.
pub const GRANTED: Name = name!("granted");
pub(crate) const PRESENTED: Name = name!("presented");
pub(crate) const VARS: Name = name!("vars");
pub(crate) const ROLE_VARS: Name = name!("role-vars");
pub(crate) const ABILITY_VARS: Name = name!("ability-vars");
pub(crate) const TEAM_VARS: Name = name!("team-vars");
/// The fact on a seat or the game that keeps the cards and tokens in each of its zones.
pub const ZONES: Name = name!("zones");
pub(crate) const CHANNELS: Name = name!("channels");
pub(crate) const DEFERRED: Name = name!("deferred");
pub(crate) const REVEALS: Name = name!("reveals");
pub(crate) const MEMO: Name = name!("memo");
pub(crate) const WHEN: Name = name!("when");

/// The seat fact on a seat whose death the table wasn't told of, set by a hidden `kill`: a record
/// of its `cause` and what the `victim` knows, `not-told` or `told`. Modules announce no death
/// while it's set, and clearing it reveals the death
/// ([ADR 0040](../../../../docs/adr/0040-shown-alive-and-hidden-deaths.md)). The Narrator sees it.
pub const HIDDEN_DEATH: Name = name!("hidden-death");

/// The seat fact, `true` on a seat whose information is false: everything its abilities tell it
/// is replaced with a false answer, as a malfunctioning ability's is, while the rest of what they
/// do works. A game rule sets it, such as two Narrators, one of whom lies
/// ([ADR 0041](../../../../docs/adr/0041-two-narrators-as-a-game-rule.md)). The Narrator sees it.
pub const LIED_TO: Name = name!("lied-to");

/// The seat fact listing the roles a seat is owed a first night as, because it gained them
/// mid-game with `on-enter: night`. The host that runs nights reads it, and removes a role once
/// the seat has had its turn.
pub const FIRST_NIGHTS: Name = name!("first-nights");

/// The facts the language keeps for itself, which the Narrator's list of facts leaves out.
pub const WORKING: [Name; 13] = [
    MARKERS,
    GRANTED,
    FIRST_NIGHTS,
    PRESENTED,
    VARS,
    ROLE_VARS,
    ABILITY_VARS,
    TEAM_VARS,
    CHANNELS,
    DEFERRED,
    REVEALS,
    MEMO,
    WHEN,
];

/// The seat fact naming a role the seat believes it holds but doesn't. The seat also holds that
/// role's abilities, which always malfunction. The setup writes it.
pub const BELIEVES: Name = name!("believes");
/// The public game fact listing the setup's roles, which the setup announces. Once it's
/// announced, the roles in and out of play are drawn from it rather than from every role in the
/// rules.
pub const ROLE_LIST: Name = name!("role-list");

/// The marker kind that makes a seat's abilities malfunction.
pub const MALFUNCTION: Name = name!("malfunction");

// Field names inside stored records.
pub(crate) const F_KIND: Name = name!("kind");
pub(crate) const F_OWNER: Name = name!("owner");
pub(crate) const F_VALUE: Name = name!("value");
pub(crate) const F_STACKS: Name = name!("stacks");
pub(crate) const F_UNTIL: Name = name!("until");
pub(crate) const F_SCOPE: Name = name!("scope");
pub(crate) const F_ABILITY: Name = name!("ability");
pub(crate) const F_SOURCE: Name = name!("source");
pub(crate) const F_SITE: Name = name!("site");
pub(crate) const F_TEAM: Name = name!("team");
pub(crate) const F_BORROWED: Name = name!("borrowed");
/// On a granted copy: `true` while it's owed a first night (see [`FIRST_NIGHTS`]). Hosts that
/// give it the night clear it.
pub const F_FIRST_NIGHT: Name = name!("first-night");
pub(crate) const F_FACET: Name = name!("facet");
pub(crate) const F_AS: Name = name!("as");
pub(crate) const F_TO: Name = name!("to");
pub(crate) const F_LAYER: Name = name!("layer");
pub(crate) const F_HOLDER: Name = name!("holder");
pub(crate) const F_ME: Name = name!("me");
pub(crate) const F_ENV: Name = name!("env");
pub(crate) const F_EVENT: Name = name!("event");
pub(crate) const F_PHASE: Name = name!("phase");
pub(crate) const F_STEP: Name = name!("step");
pub(crate) const F_OPEN: Name = name!("open");
pub(crate) const F_MEMBERS: Name = name!("members");
pub(crate) const F_ANONYMOUS: Name = name!("anonymous");
pub(crate) const F_VIEWERS: Name = name!("viewers");
pub(crate) const F_SUBJECTS: Name = name!("subjects");
pub(crate) const F_FACETS: Name = name!("facets");
pub(crate) const F_LENS: Name = name!("lens");
pub(crate) const F_SHOWN: Name = name!("shown");
pub(crate) const F_KEY: Name = name!("key");
pub(crate) const F_STAMP: Name = name!("stamp");
pub(crate) const F_LAST: Name = name!("last");
pub(crate) const F_SPENT: Name = name!("spent");
pub(crate) const F_USED: Name = name!("used");
pub(crate) const F_USED_AT: Name = name!("used-at");
pub(crate) const F_LAST_USE: Name = name!("last-use");
pub(crate) const ITSELF: Name = name!("itself");
pub(crate) const CHECKS: Name = name!("checks");

/// Reads a fact from the truth layer.
pub(crate) fn fact(state: &GameState, subject: Subject, fact: &Name) -> Value {
    state
        .truth
        .get(subject, &Fact(fact.clone()))
        .cloned()
        .unwrap_or(Value::Unit)
}

/// The setup's role list as last announced, or empty if there's none.
pub(crate) fn role_list(state: &GameState) -> Vec<Value> {
    let fact = Fact(ROLE_LIST);
    state
        .knowledge
        .public
        .iter()
        .rev()
        .find(|known| known.about == Subject::Game && known.fact == fact)
        .and_then(|known| known.value.as_list().map(<[Value]>::to_vec))
        .unwrap_or_default()
}

/// Reads a list fact, treating an unset fact as empty.
pub(crate) fn list(state: &GameState, subject: Subject, name: &Name) -> Vec<Value> {
    match fact(state, subject, name) {
        Value::List(items) => items,
        _ => Vec::new(),
    }
}

/// Reads a map fact, treating an unset fact as empty.
pub(crate) fn map(state: &GameState, subject: Subject, name: &Name) -> BTreeMap<Name, Value> {
    match fact(state, subject, name) {
        Value::Map(entries) => entries,
        _ => BTreeMap::new(),
    }
}

/// Builds a record from its fields.
pub(crate) fn record<const N: usize>(fields: [(Name, Value); N]) -> Value {
    Value::Map(fields.into_iter().collect())
}

/// The markers on something, each with its value, or true if it has none. The Narrator sees these
/// in place of the list they're kept in.
#[must_use]
pub fn markers(state: &GameState, subject: Subject) -> BTreeMap<Fact, Value> {
    list(state, subject, &MARKERS)
        .iter()
        .filter_map(|marker| {
            let kind = field(marker, &F_KIND).as_name()?.clone();
            let value = match field(marker, &F_VALUE) {
                Value::Unit => Value::Bool(true),
                value => value.clone(),
            };
            Some((Fact(kind), value))
        })
        .collect()
}

/// Who placed the latest marker of `kind` on something, if there's one: a seat, or nobody if it was the game's own.
#[must_use]
pub fn marked_by(state: &GameState, subject: Subject, kind: &Name) -> Option<Option<SeatId>> {
    let markers = list(state, subject, &MARKERS);
    let mut of_kind = markers.iter().rev();
    let found = of_kind.find(|marker| field(marker, &F_KIND).as_name() == Some(kind));
    found.map(|marker| field(marker, &F_OWNER).as_seat())
}

/// Places a lasting marker of `kind` on a seat, owned by `owner`, as a module does before any
/// ability runs, such as the setup placing a decoy. Returns the write, which replaces any marker
/// of that kind the same owner already placed there. Truth viewers alone see it.
#[must_use]
pub fn place_marker(state: &GameState, seat: SeatId, kind: &Name, owner: SeatId) -> Event {
    let subject = Subject::Seat(seat);
    let owner = Value::Seat(owner);
    let mut list = list(state, subject, &MARKERS);
    list.retain(|m| !(field(m, &F_KIND).as_name() == Some(kind) && field(m, &F_OWNER) == &owner));
    list.push(record([
        (F_KIND, Value::Name(kind.clone())),
        (F_OWNER, owner.clone()),
        (F_VALUE, Value::Unit),
        (F_STACKS, Value::Int(1)),
        (F_UNTIL, Value::Unit),
        (F_SCOPE, Value::Name(name!("player"))),
        (F_ABILITY, Value::Unit),
        (F_SOURCE, owner),
        (F_SITE, site_value(&[])),
    ]));
    Event::TruthSet {
        subject,
        fact: Fact(MARKERS),
        value: Value::List(list),
    }
}

/// A variable that stays with a player, as abilities read it with `scope: player`. Unit if it isn't
/// set.
#[must_use]
pub fn player_var(state: &GameState, seat: SeatId, name: &Name) -> Value {
    let vars = map(state, Subject::Seat(seat), &VARS);
    vars.get(name).cloned().unwrap_or(Value::Unit)
}

/// The event that sets a variable that stays with a player.
#[must_use]
pub fn put_player_var(state: &GameState, seat: SeatId, name: &Name, value: Value) -> Event {
    let subject = Subject::Seat(seat);
    let mut vars = map(state, subject, &VARS);
    vars.insert(name.clone(), value);
    Event::TruthSet {
        subject,
        fact: Fact(VARS),
        value: Value::Map(vars),
    }
}

/// What's in a zone, top first. A zone nothing has been put in is empty.
#[must_use]
pub fn zone(state: &GameState, subject: Subject, zone: &Name) -> Vec<Value> {
    match map(state, subject, &ZONES).remove(zone) {
        Some(Value::List(items)) => items,
        _ => Vec::new(),
    }
}

/// The write that leaves a zone with these items, top first, as a module does when it moves cards
/// itself. Truth viewers alone see it.
#[must_use]
pub fn put_zone(state: &GameState, subject: Subject, zone: &Name, items: Vec<Value>) -> Event {
    let mut zones = map(state, subject, &ZONES);
    zones.insert(zone.clone(), Value::List(items));
    Event::TruthSet {
        subject,
        fact: Fact(ZONES),
        value: Value::Map(zones),
    }
}

/// How many markers of this kind a seat has, each counted as often as it's stacked.
#[must_use]
pub fn count_markers(state: &GameState, seat: SeatId, kind: &Name) -> i64 {
    list(state, Subject::Seat(seat), &MARKERS)
        .iter()
        .filter(|m| field(m, &F_KIND).as_name() == Some(kind))
        .map(|m| field(m, &F_STACKS).as_int().unwrap_or(1))
        .fold(0, i64::saturating_add)
}

/// The write that takes every marker of this kind from a seat, as a module does once it has acted
/// on them. Truth viewers alone see it.
#[must_use]
pub fn clear_markers(state: &GameState, seat: SeatId, kind: &Name) -> Event {
    let subject = Subject::Seat(seat);
    let mut list = list(state, subject, &MARKERS);
    list.retain(|m| field(m, &F_KIND).as_name() != Some(kind));
    Event::TruthSet {
        subject,
        fact: Fact(MARKERS),
        value: Value::List(list),
    }
}

/// A field of a record, or unit.
pub(crate) fn field<'a>(record: &'a Value, name: &Name) -> &'a Value {
    record.get(name).unwrap_or(&Value::Unit)
}

/// A seat as a value, or unit for none.
pub(crate) fn seat_value(seat: Option<SeatId>) -> Value {
    seat.map_or(Value::Unit, Value::Seat)
}

/// Whether a seat is alive. A seat with no `alive` fact is alive.
pub(crate) fn alive(state: &GameState, seat: SeatId) -> bool {
    fact(state, Subject::Seat(seat), &ALIVE)
        .as_bool()
        .unwrap_or(true)
}

/// What the victim of a hidden death knows, if the seat's death is hidden.
#[must_use]
pub fn hidden_death(state: &GameState, seat: SeatId) -> Option<Victim> {
    let record = fact(state, Subject::Seat(seat), &HIDDEN_DEATH);
    if record == Value::Unit {
        return None;
    }
    Some(match field(&record, &name!("victim")).as_name() {
        Some(told) if *told == Victim::Told.name() => Victim::Told,
        _ => Victim::NotTold,
    })
}

/// Whether what a seat's abilities tell it is false, through [`LIED_TO`].
#[must_use]
pub fn lied_to(state: &GameState, seat: SeatId) -> bool {
    fact(state, Subject::Seat(seat), &LIED_TO) == Value::Bool(true)
}

/// Whether a seat's abilities act as a dead holder's: it's dead, and doesn't think itself alive.
/// The victim of a hidden death who wasn't told plays on, and its abilities malfunction instead.
pub(crate) fn acts_dead(state: &GameState, seat: SeatId) -> bool {
    !alive(state, seat) && hidden_death(state, seat) != Some(Victim::NotTold)
}

/// The seat fact that says whether a seat is in a player state, `state-<id>`: `Bool`
/// ([ADR 0081](../../../../docs/adr/0081-player-states.md)). None if the state's name is too long
/// for one.
#[must_use]
pub fn player_state(state: &Name) -> Option<Fact> {
    Name::new(format!("state-{state}")).ok().map(Fact)
}

/// Whether a player state stops a seat's abilities
/// ([ADR 0083](../../../../docs/adr/0083-states-that-stop-abilities.md)): the last word the table
/// had on one that does is that the seat is in it.
#[must_use]
pub fn stopped(rules: &Rules, state: &GameState, seat: SeatId) -> bool {
    let states = rules.decls.states.iter();
    states
        .filter(|(_, decl)| decl.withholds.contains(&Capability::Abilities))
        .filter_map(|(id, _)| player_state(id))
        .any(|fact| {
            let mut told = state.knowledge.public.iter().rev();
            told.find(|known| known.about == Subject::Seat(seat) && known.fact == fact)
                .is_some_and(|known| known.value == Value::Bool(true))
        })
}

/// A position in an ability body, as a list.
pub(crate) fn site_value(site: &[u32]) -> Value {
    Value::List(site.iter().map(|s| Value::Int(i64::from(*s))).collect())
}

/// A position in an ability body, from a list.
pub(crate) fn site_from(value: &Value) -> Vec<u32> {
    value
        .as_list()
        .unwrap_or(&[])
        .iter()
        .filter_map(|v| v.as_int().and_then(|n| u32::try_from(n).ok()))
        .collect()
}

/// An expiry as stored. Condition expiries store only their kind: the condition is read from
/// the ability at the record's `site`.
pub(crate) fn until_value(until: &Until) -> Value {
    match until {
        Until::Game => Value::Name(name!("game")),
        Until::Dawn => Value::Name(name!("dawn")),
        Until::Dusk => Value::Name(name!("dusk")),
        Until::PhaseEnd => Value::Name(name!("phase-end")),
        Until::Next(phase) => record([(F_PHASE, Value::Name(phase.0.clone()))]),
        Until::SourceDead => Value::Name(name!("source-dead")),
        Until::HolderDead => Value::Name(name!("holder-dead")),
        Until::SourceLosesAbility => Value::Name(name!("source-loses-ability")),
        Until::Cond(_) => Value::Name(name!("cond")),
    }
}

/// A boundary that expires stored records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Boundary {
    /// The night ended.
    Dawn,
    /// The day ended.
    Dusk,
    /// The current phase ended.
    PhaseEnd,
    /// A phase started.
    Start(PhaseId),
}

/// Whether a stored expiry ends at a boundary.
pub(crate) fn expires_at(until: &Value, boundary: &Boundary) -> bool {
    match (until, boundary) {
        (Value::Name(n), Boundary::Dawn) => n.as_str() == "dawn",
        (Value::Name(n), Boundary::Dusk) => n.as_str() == "dusk",
        (Value::Name(n), Boundary::PhaseEnd) => n.as_str() == "phase-end",
        (Value::Map(_), Boundary::Start(phase)) => {
            until.get(&F_PHASE).and_then(Value::as_name) == Some(&phase.0)
        }
        _ => false,
    }
}

/// The name of a stored expiry kind, if it's one of the named kinds.
pub(crate) fn until_kind(until: &Value) -> Option<&str> {
    until.as_name().map(Name::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::BatchIndex;

    #[test]
    fn each_ending_comes_at_its_own_time_alone() {
        let name = |text: &str| Value::Name(Name::new(text).unwrap());
        let phase = |text: &str| PhaseId(Name::new(text).unwrap());
        let next = record([(F_PHASE, name("night"))]);
        let endings = [
            name("dawn"),
            name("dusk"),
            name("phase-end"),
            next,
            Value::Unit,
        ];
        for (boundary, ends) in [
            (Boundary::Dawn, [true, false, false, false, false]),
            (Boundary::Dusk, [false, true, false, false, false]),
            (Boundary::PhaseEnd, [false, false, true, false, false]),
            (
                Boundary::Start(phase("night")),
                [false, false, false, true, false],
            ),
            (Boundary::Start(phase("day")), [false; 5]),
        ] {
            let found = endings.each_ref().map(|until| expires_at(until, &boundary));
            assert_eq!(found, ends, "{boundary:?}");
        }
    }

    /// The markers on a seat once these are placed there, in turn.
    fn placed(markers: &[(&str, u16)]) -> Vec<(String, SeatId)> {
        let seat = SeatId(0);
        let mut state = GameState::new(3);
        for (kind, owner) in markers {
            let kind = Name::new(*kind).unwrap();
            let write = place_marker(&state, seat, &kind, SeatId(*owner));
            state.apply(&write, BatchIndex(0)).unwrap();
        }
        let kept = list(&state, Subject::Seat(seat), &MARKERS);
        let one = |marker: &Value| {
            let kind = field(marker, &F_KIND).as_name().unwrap().to_string();
            (kind, field(marker, &F_OWNER).as_seat().unwrap())
        };
        kept.iter().map(one).collect()
    }

    #[test]
    fn a_marker_replaces_only_its_owners_own_of_that_kind() {
        let is = |kind: &str, owner| (kind.to_owned(), SeatId(owner));
        let all = [("decoy", 1), ("decoy", 2), ("red", 1), ("decoy", 1)];
        assert_eq!(placed(&all), [is("decoy", 2), is("red", 1), is("decoy", 1)]);
    }
}
