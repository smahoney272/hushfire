//! End checks: whether a team has won.
//!
//! The check runs when its phase starts. A plan puts it in a short phase of its own after anything
//! that can kill, such as `dusk` after the day and `dawn` after the night, with exits on
//! [`TEAM_WON`] (end the game), [`GAME_DRAWN`] (end it with no winner) and [`GAME_CONTINUES`]
//! (move on). It reads the truth directly, because it runs the game rather than being an ability: a
//! seat's [`TEAM`], [`CATEGORY`] and [`ALIVE`](super::ALIVE) facts.
//!
//! # Settings
//!
//! `rules`: a list, checked in order. The first that holds wins the game. Each rule is a map:
//!
//! | `when`          | Also needs           | The team in `wins` wins when                                 |
//! | --------------- | -------------------- | ------------------------------------------------------------ |
//! | `none-left`     | `of` or `category`   | no living seat is on the team in `of`, or in the category. `of` can list several teams |
//! | `only-left`     |                      | every living seat is on it, and at least one lives           |
//! | `at-least-half` |                      | at least half the living are on it, and at least one lives   |
//! | `alive-at-most` | `count`              | at most `count` seats live, and at least one is on it        |
//! | `track-reaches` | `track`, `count`     | the [track](crate::missions::tracks) stands at `count` or more |
//!
//! `travellers`: `count` (the default) or `leave-out`. With `leave-out`, seats whose drop-in role
//! the table was told ([`DROP_IN_ROLE`](crate::setup::DROP_IN_ROLE)) are left out of every rule:
//! they aren't counted among the living or on their team. A result from an ability still counts.
//!
//! # Abilities
//!
//! With a pack's rules, the check also honours what abilities decide:
//!
//! - **A result** from the language's `win` step decides the game before any rule. The first one
//!   in the game counts, or the first in the round if the game keeps [scores](crate::scores). Its `who` names teams, or seats, which count for their team. `win` and
//!   `co-win` win for them; `lose` wins for every other team the rules name; `draw` ends the game
//!   with [`GAME_DRAWN`].
//! - **Intercepts on `team-won`** see `{team}`, and `teams` for a shared win, before it's
//!   announced. Cancelling it blocks
//!   the win and the game goes on. Rewriting `team` puts another team in that team's place;
//!   rewriting `teams` sets every winner. Intercepts run in their layers' order, so later layers
//!   see earlier changes. A Narrator's `declare` isn't intercepted.
//!
//! With no rules, only the Narrator ends the game. The check still publishes [`GAME_CONTINUES`] as
//! soon as its phase starts, so a phase with an exit on that moves on before the Narrator can
//! declare. Give such a phase an `advance` exit instead, or put the check beside another module in
//! a phase that lasts, such as the vote.
//!
//! # Commands
//!
//! The Narrator may send `declare` with a team name, for games whose end the Narrator checks.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use hushfire_engine::event::Event;
use hushfire_engine::id::{Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::language::events::{ABILITIES, RESULT};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{EventDecl, Heard, Module, ModuleContext, Refusal, Unattended};
use hushfire_engine::name;
use hushfire_engine::projection::PublicView;
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{self, NarratorParts, TableParts, of_module};
use hushfire_engine::screen::prompt::{Args, Choice, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use super::settings::{Fields, SettingsError, wrong};
use super::{TEAM, living};
use crate::abilities::answer_correction;
use crate::abilities::{Table, reveal_hidden_deaths};
use crate::missions::tracks::standing;
use crate::scores::{self, this_round};
pub use crate::setup::CATEGORY;
use crate::setup::travellers;

/// The end check's identifier.
pub const END_CHECK: ModuleId = ModuleId(name!("end-check"));

/// A team won. Public. Data: `{team}`.
pub const TEAM_WON: Name = name!("team-won");
/// No team has won yet. Public.
pub const GAME_CONTINUES: Name = name!("game-continues");
/// The game ended with no winner. Public.
pub const GAME_DRAWN: Name = name!("game-drawn");

const RULES: Name = name!("rules");
const TRAVELLERS: Name = name!("travellers");
const WINS: Name = name!("wins");
const WHEN: Name = name!("when");
const OF: Name = name!("of");
const CATEGORY_KEY: Name = name!("category");
const COUNT: Name = name!("count");
const TRACK: Name = name!("track");
const TEAM_KEY: Name = name!("team");
const TEAMS_KEY: Name = name!("teams");
const WHO: Name = name!("who");

/// When a rule's team wins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Condition {
    /// No living seat is on any of these teams.
    NoneLeft(Vec<Name>),
    /// No living seat is in this category.
    NoneOfCategory(Name),
    /// At most this many seats live.
    AliveAtMost(u32),
    /// This track stands at this number or higher, whoever lives.
    TrackReaches(Name, u32),
    /// Every living seat is on the winning team.
    OnlyLeft,
    /// At least half the living are on the winning team.
    AtLeastHalf,
}

/// One way to win.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WinRule {
    /// The team that wins.
    pub wins: Name,
    /// When it wins.
    pub when: Condition,
}

/// Whether the rules count travellers: seats whose drop-in role the table was told.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Travellers {
    /// They count like any other seat.
    #[default]
    Count,
    /// They're left out of every rule.
    LeaveOut,
}

/// The end check's settings in one phase.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EndCheckSettings {
    /// The rules, checked in order.
    pub rules: Vec<WinRule>,
    /// Whether the rules count travellers.
    pub travellers: Travellers,
}

impl EndCheckSettings {
    /// Reads the settings from a phase plan.
    ///
    /// # Errors
    ///
    /// Returns a [`SettingsError`] if a setting or rule is unknown or wrong.
    pub fn parse(settings: &Value) -> Result<Self, SettingsError> {
        let fields = Fields::new(settings, &[RULES, TRAVELLERS])?;
        let travellers = fields.choice(
            &TRAVELLERS,
            &[
                (name!("count"), Travellers::Count),
                (name!("leave-out"), Travellers::LeaveOut),
            ],
            Travellers::Count,
        )?;
        let Some(rules) = fields.get(&RULES) else {
            return Ok(Self {
                rules: Vec::new(),
                travellers,
            });
        };
        let rules = rules
            .as_list()
            .ok_or_else(|| wrong(&RULES, "a list of rules"))?
            .iter()
            .map(rule)
            .collect::<Result<_, _>>()?;
        Ok(Self { rules, travellers })
    }

    /// The tracks the rules wait for.
    pub(crate) fn tracks(&self) -> impl Iterator<Item = &Name> {
        self.rules.iter().filter_map(|rule| match &rule.when {
            Condition::TrackReaches(track, _) => Some(track),
            _ => None,
        })
    }

    /// The team that has won, if any.
    #[must_use]
    pub fn winner(&self, state: &GameState) -> Option<&Name> {
        let fact = |seat: SeatId, fact: &Fact| {
            state
                .truth
                .get(Subject::Seat(seat), fact)
                .and_then(Value::as_name)
        };
        let left_out = match self.travellers {
            Travellers::Count => BTreeSet::new(),
            Travellers::LeaveOut => travellers(
                state
                    .knowledge
                    .public
                    .iter()
                    .map(|k| (k.about, &k.fact, &k.value)),
            ),
        };
        let counted: Vec<SeatId> = living(state).filter(|s| !left_out.contains(s)).collect();
        let teams: Vec<Option<&Name>> = counted.iter().map(|s| fact(*s, &TEAM)).collect();
        let categories: Vec<Option<&Name>> = counted.iter().map(|s| fact(*s, &CATEGORY)).collect();
        let on = |team: &Name| teams.iter().filter(|t| **t == Some(team)).count();
        self.rules
            .iter()
            .find(|rule| {
                let ours = on(&rule.wins);
                match &rule.when {
                    Condition::NoneLeft(others) => others.iter().all(|other| on(other) == 0),
                    Condition::NoneOfCategory(category) => !categories.contains(&Some(category)),
                    Condition::OnlyLeft => ours > 0 && ours == teams.len(),
                    Condition::AtLeastHalf => ours > 0 && ours * 2 >= teams.len(),
                    Condition::TrackReaches(track, n) => standing(state, track) >= i64::from(*n),
                    Condition::AliveAtMost(n) => {
                        ours > 0 && u32::try_from(teams.len()).is_ok_and(|alive| alive <= *n)
                    }
                }
            })
            .map(|rule| &rule.wins)
    }
}

/// One team, or a list of at least one.
fn teams_in(value: &Value) -> Result<Vec<Name>, SettingsError> {
    let teams = match value {
        Value::Name(team) => Some(vec![team.clone()]),
        Value::List(teams) => teams.iter().map(|t| t.as_name().cloned()).collect(),
        _ => None,
    };
    teams
        .filter(|teams| !teams.is_empty())
        .ok_or_else(|| wrong(&OF, "a team or a list of teams"))
}

fn rule(value: &Value) -> Result<WinRule, SettingsError> {
    let fields = Fields::new(value, &[WINS, WHEN, OF, CATEGORY_KEY, COUNT, TRACK])?;
    let wins = fields
        .name(&WINS)?
        .ok_or(SettingsError::Needs(RULES, WINS))?;
    let of = fields.get(&OF).map(teams_in).transpose()?;
    let category = fields.name(&CATEGORY_KEY)?;
    let count = fields.int(&COUNT, 0, u32::from(u16::MAX))?;
    let track = fields.name(&TRACK)?;
    let when = fields.name(&WHEN)?;
    let when = when.as_ref().map(Name::as_str);
    // Each condition takes only the extra setting it needs.
    let extra = [
        (&OF, of.is_some()),
        (&CATEGORY_KEY, category.is_some()),
        (&COUNT, count.is_some()),
        (&TRACK, track.is_some()),
    ];
    let needs: &[&Name] = match when {
        Some("none-left") => &[&OF, &CATEGORY_KEY],
        Some("alive-at-most") => &[&COUNT],
        Some("track-reaches") => &[&TRACK, &COUNT],
        Some("only-left" | "at-least-half") => &[],
        _ => {
            return Err(wrong(
                &WHEN,
                "one of none-left, only-left, at-least-half, alive-at-most, track-reaches",
            ));
        }
    };
    if let Some((key, _)) = extra.iter().find(|(key, set)| *set && !needs.contains(key)) {
        return Err(SettingsError::Conflict(WHEN, (*key).clone()));
    }
    if when == Some("track-reaches") {
        return Ok(WinRule {
            wins,
            when: Condition::TrackReaches(
                track.ok_or(SettingsError::Needs(WHEN, TRACK))?,
                count.ok_or(SettingsError::Needs(WHEN, COUNT))?,
            ),
        });
    }
    let when = match (when, of, category, count) {
        (Some("none-left"), Some(_), Some(_), _) => {
            return Err(SettingsError::Conflict(OF, CATEGORY_KEY));
        }
        (Some("none-left"), Some(of), None, _) => Condition::NoneLeft(of),
        (Some("none-left"), None, Some(category), _) => Condition::NoneOfCategory(category),
        (Some("none-left"), None, None, _) => return Err(SettingsError::Needs(WHEN, OF)),
        (Some("alive-at-most"), _, _, Some(n)) => Condition::AliveAtMost(n),
        (Some("alive-at-most"), _, _, None) => return Err(SettingsError::Needs(WHEN, COUNT)),
        (Some("only-left"), ..) => Condition::OnlyLeft,
        _ => Condition::AtLeastHalf,
    };
    Ok(WinRule { wins, when })
}

/// An input in which the Narrator declares that `team` has won.
#[must_use]
pub fn declare(team: Name) -> Input {
    Input::Command(Command {
        actor: Actor::Facilitator,
        module: END_CHECK,
        action: name!("declare"),
        args: Value::Name(team),
    })
}

/// Checks whether a team has won. See the [module docs](self).
#[derive(Debug, Clone, Default)]
pub struct EndCheck {
    rules: Option<Arc<Rules>>,
}

impl EndCheck {
    /// An end check that honours what a pack's abilities decide.
    #[must_use]
    pub fn with_rules(rules: Arc<Rules>) -> Self {
        Self { rules: Some(rules) }
    }
}

impl EndCheck {
    /// Whether the game ends, as the module's events: a win, a draw, or carrying on.
    fn check(&self, ctx: &ModuleContext<'_>, rng: &mut DetRng) -> Vec<Event> {
        // Bad settings are caught when the pack is compiled; here they mean the Narrator decides.
        let settings = EndCheckSettings::parse(ctx.settings).unwrap_or_default();
        let decided = match result(ctx, &settings) {
            Some(Decided::Drawn) => return vec![public(GAME_DRAWN, Value::Unit)],
            Some(Decided::Won(teams)) => Some(teams),
            None => settings.winner(ctx.state).map(|team| vec![team.clone()]),
        };
        let Some(teams) = decided else {
            return vec![public(GAME_CONTINUES, Value::Unit)];
        };
        let Some(rules) = self.rules.as_deref() else {
            return vec![won(&teams)];
        };
        // Intercepts may block the win or change who won.
        let data = won_data(&teams);
        let table = Table::new(rules, ctx);
        let (data, mut events) = table.intercept(TEAM_WON, data, rng);
        let teams = data.as_ref().map(|data| rewritten(&teams, data));
        events.push(match teams {
            Some(teams) if !teams.is_empty() => won(&teams),
            _ => public(GAME_CONTINUES, Value::Unit),
        });
        events
    }
}

/// The module's events, with every hidden death revealed first if they end the game: the table
/// sees how it really stands ([ADR 0040](../../../../docs/adr/0040-shown-alive-and-hidden-deaths.md)).
fn ending(state: &GameState, mut events: Vec<Event>) -> Vec<Event> {
    let ends = events.iter().any(
        |e| matches!(e, Event::Module { name, .. } if *name == TEAM_WON || *name == GAME_DRAWN),
    );
    if ends {
        let mut revealed = reveal_hidden_deaths(state);
        revealed.append(&mut events);
        return revealed;
    }
    events
}

impl Module for EndCheck {
    fn id(&self) -> ModuleId {
        END_CHECK
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![
            EventDecl::new(TEAM_WON, VisibilityClass::Public),
            EventDecl::new(GAME_DRAWN, VisibilityClass::Public),
            EventDecl::new(GAME_CONTINUES, VisibilityClass::Public),
        ]
    }

    fn on_heard(
        &self,
        ctx: &ModuleContext<'_>,
        from: &Heard,
        events: &[Event],
        rng: &mut DetRng,
    ) -> Vec<Event> {
        answer_correction(self.rules.as_deref(), ctx, from, events, rng)
    }

    fn abilities(&self) -> Option<&Rules> {
        self.rules.as_deref()
    }

    fn check_settings(&self, _: &PhaseId, settings: &Value) -> Result<(), String> {
        EndCheckSettings::parse(settings)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn unattended(&self, settings: &Value) -> Unattended {
        let _ = settings;
        // Only an ability draws a game, and a pack with one needs that exit with a Narrator too.
        Unattended::Ends(vec![TEAM_WON, GAME_CONTINUES])
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, rng: &mut DetRng) -> Vec<Event> {
        let events = self.check(ctx, rng);
        ending(ctx.state, events)
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        _rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        if command.action != name!("declare") {
            return Err(Refusal(name!("unknown-action")));
        }
        if command.actor != Actor::Facilitator {
            return Err(Refusal(name!("not-allowed")));
        }
        let team = command.args.as_name().ok_or(Refusal(name!("bad-team")))?;
        Ok(ending(ctx.state, vec![won(std::slice::from_ref(team))]))
    }
    fn table(&self, view: &PublicView, _settings: &Value) -> TableParts {
        TableParts {
            // A round's winner makes way for the next round.
            winner: of_module(scores::since_scored(&view.events), &END_CHECK)
                .rev()
                .find(|(name, _)| **name == TEAM_WON)
                .and_then(|(_, data)| data.get(&TEAM_KEY)?.as_name().cloned()),
            ..TableParts::default()
        }
    }

    fn narrator(&self, _state: &GameState, view: &PublicView, settings: &Value) -> NarratorParts {
        // Only the teams the rules name are known here.
        let teams: BTreeSet<Name> = EndCheckSettings::parse(settings)
            .unwrap_or_default()
            .rules
            .into_iter()
            .map(|rule| rule.wins)
            .collect();
        if teams.is_empty() {
            return NarratorParts::default();
        }
        let choices = teams
            .into_iter()
            .map(|team| Choice {
                wording: Text::new(format!("team-{team}")),
                id: team,
            })
            .collect();
        NarratorParts {
            offers: vec![Offer {
                prompt: Prompt::offered(
                    format!("declare-{}", view.phases_entered()),
                    name!("declare"),
                    PromptKind::ChooseOptions {
                        choices,
                        least: 1,
                        most: 1,
                    },
                    Text::new("declare-winner"),
                ),
                reply: Reply::new(name!("declare"), Args::Answer),
            }],
            ..NarratorParts::default()
        }
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        if *name == GAME_CONTINUES {
            return None;
        }
        let shared = data
            .get(&TEAMS_KEY)
            .and_then(Value::as_list)
            .is_some_and(|teams| teams.len() > 1);
        if *name == TEAM_WON && shared {
            let mut text = describe::story(&name!("teams-won"), data);
            text.details.remove(&TEAM_KEY);
            return Some(text);
        }
        Some(describe::story(name, data))
    }
}

/// What a result from abilities decided.
enum Decided {
    Won(Vec<Name>),
    Drawn,
}

/// The first result abilities declared in the game, or in this round of a match, if any.
fn result(ctx: &ModuleContext<'_>, settings: &EndCheckSettings) -> Option<Decided> {
    let data = this_round(ctx.history)
        .iter()
        .find_map(|event| match event {
            Event::Module {
                module, name, data, ..
            } if *module == ABILITIES && *name == RESULT => Some(data),
            _ => None,
        })?;
    let mut named: Vec<Name> = Vec::new();
    for who in data.get(&WHO).and_then(Value::as_list).unwrap_or_default() {
        let team = match who {
            Value::Name(team) => Some(team),
            Value::Seat(seat) => ctx
                .state
                .truth
                .get(Subject::Seat(*seat), &TEAM)
                .and_then(Value::as_name),
            _ => None,
        };
        if let Some(team) = team.filter(|t| !named.contains(t)) {
            named.push(team.clone());
        }
    }
    let outcome = data.get(&name!("result")).and_then(Value::as_name);
    match outcome.map(Name::as_str) {
        Some("draw") => Some(Decided::Drawn),
        Some("lose") => {
            let mut others: Vec<Name> = Vec::new();
            for rule in &settings.rules {
                if !named.contains(&rule.wins) && !others.contains(&rule.wins) {
                    others.push(rule.wins.clone());
                }
            }
            (!others.is_empty()).then_some(Decided::Won(others))
        }
        _ => (!named.is_empty()).then_some(Decided::Won(named)),
    }
}

/// Who won once intercepts have had their say. An intercept that rewrote `teams` decides the
/// whole list. Otherwise a rewritten `team` takes the place of the team it named.
fn rewritten(before: &[Name], data: &Value) -> Vec<Name> {
    let names = |value: Option<&Value>| -> Vec<Name> {
        value
            .and_then(Value::as_list)
            .unwrap_or_default()
            .iter()
            .filter_map(Value::as_name)
            .cloned()
            .collect()
    };
    let listed = data
        .get(&TEAMS_KEY)
        .map_or_else(|| before.to_vec(), |teams| names(Some(teams)));
    let mut teams = if listed == before {
        let team = data.get(&TEAM_KEY).and_then(Value::as_name).cloned();
        team.into_iter()
            .chain(before.iter().skip(1).cloned())
            .collect()
    } else {
        listed
    };
    let mut seen = BTreeSet::new();
    teams.retain(|team| seen.insert(team.clone()));
    teams
}

/// The data of a win: the first team, and for a shared win every team that won.
fn won_data(teams: &[Name]) -> Value {
    let first = teams.first().cloned().map_or(Value::Unit, Value::Name);
    let mut data = BTreeMap::from([(TEAM_KEY, first)]);
    if teams.len() > 1 {
        let all = teams.iter().cloned().map(Value::Name).collect();
        data.insert(TEAMS_KEY, Value::List(all));
    }
    Value::Map(data)
}

fn won(teams: &[Name]) -> Event {
    public(TEAM_WON, won_data(teams))
}

fn public(name: Name, data: Value) -> Event {
    Event::Module {
        module: END_CHECK,
        name,
        data,
        visibility: Visibility::Public,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use hushfire_engine::id::{BatchIndex, SeatId};

    use hushfire_engine::id::Fact;
    use hushfire_engine::language::store::HIDDEN_DEATH;

    use super::*;
    use crate::day::ALIVE;

    const VILLAGE: Name = name!("village");
    const PACK: Name = name!("pack");

    fn rule_value(wins: Name, when: &str, of: Option<Name>) -> Value {
        let mut m = BTreeMap::from([
            (WINS, Value::Name(wins)),
            (WHEN, Value::Name(Name::new(when).unwrap())),
        ]);
        if let Some(of) = of {
            m.insert(OF, Value::Name(of));
        }
        Value::Map(m)
    }

    fn settings(rules: Vec<Value>) -> EndCheckSettings {
        let v = Value::Map(BTreeMap::from([(RULES, Value::List(rules))]));
        EndCheckSettings::parse(&v).unwrap()
    }

    /// The usual two-team rules: the village wins when the pack is gone, the pack when it's at
    /// least half of the living.
    fn village_and_pack() -> EndCheckSettings {
        settings(vec![
            rule_value(VILLAGE, "none-left", Some(PACK)),
            rule_value(PACK, "at-least-half", None),
        ])
    }

    /// A state with these teams, and the seats in `dead` dead.
    fn table(teams: &[Name], dead: &[u16]) -> GameState {
        let n = u16::try_from(teams.len()).unwrap();
        let mut state = GameState::new(n);
        for (i, team) in (0..n).zip(teams) {
            let set = |fact, value| Event::TruthSet {
                subject: Subject::Seat(SeatId(i)),
                fact,
                value,
            };
            state
                .apply(&set(TEAM, Value::Name(team.clone())), BatchIndex(0))
                .unwrap();
            if dead.contains(&i) {
                state
                    .apply(&set(ALIVE, Value::Bool(false)), BatchIndex(0))
                    .unwrap();
            }
        }
        state
    }

    /// Seat `seat`'s death is hidden from the table.
    fn hide(state: &mut GameState, seat: u16) {
        let hidden = Event::TruthSet {
            subject: Subject::Seat(SeatId(seat)),
            fact: Fact(HIDDEN_DEATH),
            value: Value::Map(BTreeMap::from([(
                name!("victim"),
                Value::Name(name!("not-told")),
            )])),
        };
        state.apply(&hidden, BatchIndex(1)).unwrap();
    }

    #[test]
    fn the_end_of_the_game_reveals_every_hidden_death_first() {
        let mut state = table(&[VILLAGE, VILLAGE, PACK], &[2]);
        hide(&mut state, 2);
        assert_eq!(
            village_and_pack().winner(&state),
            Some(&VILLAGE),
            "the truth counts"
        );
        let events = ending(&state, vec![won(&[VILLAGE])]);
        let seat = Subject::Seat(SeatId(2));
        assert_eq!(
            events,
            [
                Event::TruthSet {
                    subject: seat,
                    fact: Fact(HIDDEN_DEATH),
                    value: Value::Unit,
                },
                Event::Announced {
                    about: seat,
                    fact: ALIVE,
                    value: Value::Bool(false),
                },
                won(&[VILLAGE]),
            ]
        );
    }

    #[test]
    fn a_game_that_goes_on_keeps_hidden_deaths_hidden() {
        let mut state = table(&[VILLAGE, VILLAGE, VILLAGE, PACK], &[1]);
        hide(&mut state, 1);
        let going_on = vec![public(GAME_CONTINUES, Value::Unit)];
        assert_eq!(ending(&state, going_on.clone()), going_on);
    }

    #[test]
    fn nobody_wins_while_both_teams_can_still_win() {
        let state = table(&[VILLAGE, VILLAGE, VILLAGE, PACK], &[]);
        assert_eq!(village_and_pack().winner(&state), None);
    }

    #[test]
    fn the_village_wins_when_the_pack_is_dead() {
        let state = table(&[VILLAGE, VILLAGE, PACK], &[2]);
        assert_eq!(village_and_pack().winner(&state), Some(&VILLAGE));
    }

    #[test]
    fn the_pack_wins_at_half_the_living() {
        let state = table(&[VILLAGE, VILLAGE, VILLAGE, PACK], &[0, 1]);
        assert_eq!(village_and_pack().winner(&state), Some(&PACK));
    }

    #[test]
    fn the_first_rule_that_holds_wins() {
        // Everyone is dead: the village's rule comes first.
        let state = table(&[VILLAGE, PACK], &[0, 1]);
        assert_eq!(village_and_pack().winner(&state), Some(&VILLAGE));
    }

    #[test]
    fn only_left_needs_every_living_seat() {
        let rules = settings(vec![rule_value(PACK, "only-left", None)]);
        assert_eq!(rules.winner(&table(&[VILLAGE, PACK], &[])), None);
        assert_eq!(rules.winner(&table(&[VILLAGE, PACK], &[0])), Some(&PACK));
        assert_eq!(rules.winner(&table(&[VILLAGE, PACK], &[0, 1])), None);
    }

    #[test]
    fn none_left_can_count_a_category() {
        let rules = EndCheckSettings::parse(&Value::Map(BTreeMap::from([(
            RULES,
            Value::List(vec![Value::Map(BTreeMap::from([
                (WINS, Value::Name(VILLAGE)),
                (WHEN, Value::Name(name!("none-left"))),
                (CATEGORY_KEY, Value::Name(name!("wisp"))),
            ]))]),
        )])))
        .unwrap();
        let mut state = table(&[PACK, PACK, VILLAGE], &[]);
        for (seat, category) in [(0, "wisp"), (1, "thrall")] {
            let set = Event::TruthSet {
                subject: Subject::Seat(SeatId(seat)),
                fact: CATEGORY,
                value: Value::Name(Name::new(category).unwrap()),
            };
            state.apply(&set, BatchIndex(0)).unwrap();
        }
        assert_eq!(rules.winner(&state), None);
        let dies = Event::TruthSet {
            subject: Subject::Seat(SeatId(0)),
            fact: ALIVE,
            value: Value::Bool(false),
        };
        state.apply(&dies, BatchIndex(0)).unwrap();
        assert_eq!(
            rules.winner(&state),
            Some(&VILLAGE),
            "a thrall is still alive"
        );
    }

    #[test]
    fn alive_at_most_needs_a_winner_alive() {
        let rules = EndCheckSettings::parse(&Value::Map(BTreeMap::from([(
            RULES,
            Value::List(vec![Value::Map(BTreeMap::from([
                (WINS, Value::Name(PACK)),
                (WHEN, Value::Name(name!("alive-at-most"))),
                (COUNT, Value::Int(2)),
            ]))]),
        )])))
        .unwrap();
        let teams = [VILLAGE, VILLAGE, VILLAGE, PACK];
        assert_eq!(rules.winner(&table(&teams, &[0])), None);
        assert_eq!(rules.winner(&table(&teams, &[0, 1])), Some(&PACK));
        assert_eq!(rules.winner(&table(&teams, &[0, 3])), None);
    }

    /// The table is told seat `seat`'s drop-in role, as the Narrator's board does: it's a
    /// traveller.
    fn traveller(state: &mut GameState, seat: u16) {
        let told = Event::Announced {
            about: Subject::Seat(SeatId(seat)),
            fact: crate::setup::DROP_IN_ROLE,
            value: Value::Name(name!("drifter")),
        };
        state.apply(&told, BatchIndex(1)).unwrap();
    }

    /// The usual two-team rules, with `travellers` set.
    fn village_and_pack_with(travellers: &str) -> EndCheckSettings {
        let mut v = BTreeMap::from([(
            RULES,
            Value::List(vec![
                rule_value(VILLAGE, "none-left", Some(PACK)),
                rule_value(PACK, "at-least-half", None),
            ]),
        )]);
        v.insert(TRAVELLERS, Value::Name(Name::new(travellers).unwrap()));
        EndCheckSettings::parse(&Value::Map(v)).unwrap()
    }

    #[test]
    fn travellers_count_unless_the_settings_leave_them_out() {
        // The pack is dead but for a traveller who plays for it.
        let mut state = table(&[VILLAGE, VILLAGE, VILLAGE, PACK, PACK], &[3]);
        traveller(&mut state, 4);
        assert_eq!(
            village_and_pack().winner(&state),
            None,
            "counted by default"
        );
        assert_eq!(village_and_pack_with("count").winner(&state), None);
        assert_eq!(
            village_and_pack_with("leave-out").winner(&state),
            Some(&VILLAGE)
        );
    }

    #[test]
    fn travellers_left_out_dont_count_among_the_living() {
        // Two of the village and one of the pack, with a village traveller: the pack isn't half
        // of four, but is half of three.
        let mut state = table(&[VILLAGE, VILLAGE, PACK, VILLAGE], &[]);
        traveller(&mut state, 3);
        let rules = settings(vec![rule_value(PACK, "at-least-half", None)]);
        assert_eq!(rules.winner(&state), None);
        let mut left_out = rules.clone();
        left_out.travellers = Travellers::LeaveOut;
        assert_eq!(left_out.winner(&state), None, "one of three isn't half");
        let mut state = table(&[VILLAGE, PACK, PACK, VILLAGE], &[0]);
        traveller(&mut state, 3);
        assert_eq!(rules.winner(&state), Some(&PACK), "two of three");
        let mut state = table(&[VILLAGE, VILLAGE, PACK, VILLAGE], &[0]);
        traveller(&mut state, 3);
        assert_eq!(
            rules.winner(&state),
            None,
            "one of three, counting the traveller"
        );
        assert_eq!(
            left_out.winner(&state),
            Some(&PACK),
            "one of two, leaving them out"
        );
    }

    #[test]
    fn only_what_the_table_was_told_makes_a_traveller_for_the_end_check() {
        // A seat whose truth says it holds a drop-in role, which the table wasn't told, counts.
        let mut state = table(&[VILLAGE, VILLAGE, PACK], &[]);
        let secret = Event::TruthSet {
            subject: Subject::Seat(SeatId(2)),
            fact: crate::setup::DROP_IN_ROLE,
            value: Value::Name(name!("drifter")),
        };
        state.apply(&secret, BatchIndex(1)).unwrap();
        assert_eq!(village_and_pack_with("leave-out").winner(&state), None);
    }

    #[test]
    fn the_travellers_setting_is_count_or_leave_out() {
        let mut v = BTreeMap::from([(RULES, Value::List(vec![]))]);
        v.insert(TRAVELLERS, Value::Name(name!("ignore")));
        assert!(matches!(
            EndCheckSettings::parse(&Value::Map(v)),
            Err(SettingsError::Wrong { .. })
        ));
    }

    #[test]
    fn a_rule_can_wait_for_several_teams_to_be_gone() {
        let rule = |of: Value| {
            Value::Map(BTreeMap::from([
                (WINS, Value::Name(VILLAGE)),
                (WHEN, Value::Name(name!("none-left"))),
                (OF, of),
            ]))
        };
        let parse = |of: Value| {
            EndCheckSettings::parse(&Value::Map(BTreeMap::from([(
                RULES,
                Value::List(vec![rule(of)]),
            )])))
        };
        let loner = name!("loner");
        let both = parse(Value::List(vec![
            Value::Name(PACK),
            Value::Name(loner.clone()),
        ]))
        .unwrap();
        assert_eq!(
            both.rules[0].when,
            Condition::NoneLeft(vec![PACK, loner.clone()])
        );
        let wins = |teams: &[Name]| both.winner(&table(teams, &[])).cloned();
        assert_eq!(wins(&[VILLAGE, PACK]), None);
        assert_eq!(wins(&[VILLAGE, loner]), None);
        assert_eq!(wins(&[VILLAGE, VILLAGE]), Some(VILLAGE));
        assert!(parse(Value::List(Vec::new())).is_err());
        assert!(parse(Value::Int(1)).is_err());
    }

    #[test]
    fn rules_are_checked_when_the_pack_is_compiled() {
        let parse = |rules: Vec<Value>| {
            EndCheckSettings::parse(&Value::Map(BTreeMap::from([(RULES, Value::List(rules))])))
        };
        assert_eq!(
            parse(vec![rule_value(VILLAGE, "none-left", None)]),
            Err(SettingsError::Needs(WHEN, OF))
        );
        assert_eq!(
            parse(vec![rule_value(VILLAGE, "only-left", Some(PACK))]),
            Err(SettingsError::Conflict(WHEN, OF))
        );
        assert!(matches!(
            parse(vec![rule_value(VILLAGE, "most-left", None)]),
            Err(SettingsError::Wrong { .. })
        ));
        assert_eq!(
            EndCheckSettings::parse(&Value::Unit),
            Ok(EndCheckSettings::default())
        );
    }
}
