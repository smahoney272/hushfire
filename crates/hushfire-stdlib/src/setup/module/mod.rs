//! The setup module: deals roles when the setup phase starts, lets the Narrator review the deal,
//! then reveals each role privately.
//!
//! # Settings
//!
//! - `deal`: `random` (the default) draws from the seed. `by-hand` leaves every seat empty for the
//!   Narrator to fill, for example from physical tokens drawn at a real table.
//! - `review`: `true` holds the deal for the Narrator to check, swap or re-deal before anyone sees
//!   a role. Defaults to `false`, which reveals at once; games without a Narrator need that,
//!   because a host sees only what a player sees.
//! - `seconds`: how long players have to read their role. When [`READING_TIMER`] runs out, everyone
//!   left counts as having read it. Without it, the phase waits for them all.
//!
//! # Commands
//!
//! While the deal is under review, only the Narrator may send these:
//!
//! - `assign` `{seat, role}`: gives a seat a role and fixes it, so a re-deal keeps it.
//! - `swap` `{seat, with}`: swaps two seats' roles.
//! - `adjust` `{role, option}`: picks which of its count changes a role in play applies, for a
//!   role that offers several. A random deal picks one from the seed; this changes it. Options are
//!   numbered from 0 in the order the role lists them, given as a number or, as the board sends
//!   it, as `option-<n>`.
//! - `redeal`: draws the seats that aren't fixed again. Fixing some seats and re-dealing the rest
//!   is the mixed method.
//! - `believe` `{seat, role}`: picks the role a seat dealt a believing role believes it holds
//!   (see [`knowledge`](super::knowledge)). It must be of the category the setup names and not in
//!   play.
//! - `bluffs` `{roles}`: picks the roles shown as bluffs, from the setup's bluff categories and
//!   not in play, up to the setup's count. One role may be sent alone, as the board sends it.
//! - `mark` `{mark, seat}`: picks the seat one of the setup's marks goes on.
//!
//! Once every seat has a role, the Narrator's board offers each of the last three as a prompt
//! that can be left alone: `pick-belief` for each believing seat, `pick-bluffs`, and `place-mark`
//! for each mark whose role is in play. Each offers only what would fit, shows what's picked, and
//! keeps a role believed and a role bluffed apart.
//! - `reveal`: tells each player their role. Refused while a seat is empty. Problems with the deal
//!   are warnings, not blocks, because the Narrator has the final say. Beliefs, bluffs and marks
//!   the Narrator didn't pick, or that no longer fit the deal, are drawn from the seed here.
//!
//! Once roles are revealed, each player sends `seen` to confirm, or the Narrator sends it for them
//! with `{seat}`, for players with no phone. `all-seen` follows the last one.
//!
//! # What each viewer sees
//!
//! Players see the role list, `roles-revealed`, `all-seen`, `setup-failed`, their own role and
//! team, and, for teams that know each other, their teammates' team. A seat with a belief is told
//! the believed role and its team instead of its own. The setup's `knows` rules tell some seats a
//! fact about others, and its `bluffs` are told to the seats it names. They see nothing about the
//! deal itself: not draws, re-draws, problems, swaps, count changes picked, beliefs, marks or who
//! has confirmed. The Narrator sees everything.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::event::Event;
use hushfire_engine::id::{DeadlineId, Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command};
use hushfire_engine::language::store;
use hushfire_engine::layers::{Chooser, Look, Subject};
use hushfire_engine::module::{EventDecl, Module, ModuleContext, Refusal, Unattended};
use hushfire_engine::name;
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{NarratorParts, TableParts};
use hushfire_engine::screen::prompt::Offer;
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use super::composition::{DrawError, Picks};
use super::config::{ConfigError, RoleId, SetupConfig};
use super::deal::{self, DealError, Leanings};
use super::knowledge::{self, Chosen};
use super::screen;
use crate::data::{end_timer, event, set_game, set_timer};
use crate::day::settings::{Fields, SECONDS, SettingsError};

mod changes;
mod reveal;

/// The module's identifier, as phase plans name it.
pub const SETUP: ModuleId = ModuleId(name!("setup"));

/// The seat truth fact holding the role a seat was dealt.
pub const ROLE: Fact = Fact(name!("role"));
/// The seat truth fact holding the team of the role a seat was dealt.
pub const TEAM: Fact = Fact(name!("team"));
/// The seat fact the whole table is told when the Narrator gives a newcomer a drop-in role: the
/// role, never its side ([ADR 0034](../../../../../docs/adr/0034-drop-in-roles.md)). A seat the table
/// was told this about is a traveller, and only a traveller can be called for exile. It's only
/// ever announced, so it's read from what the table knows, never the truth: a check against it
/// can't tell anyone anything hidden.
pub const DROP_IN_ROLE: Fact = hushfire_engine::steps::DROP_IN_ROLE;

/// Whether the table was told `seat`'s drop-in role, from everything announced so far.
#[must_use]
pub fn is_traveller(state: &GameState, seat: SeatId) -> bool {
    travellers(
        state
            .knowledge
            .public
            .iter()
            .map(|k| (k.about, &k.fact, &k.value)),
    )
    .contains(&seat)
}

/// The seats whose drop-in roles the table was told, from announcements in the order they were
/// made: `(about, fact, value)`. The latest about each seat counts.
pub fn travellers<'a>(
    announced: impl IntoIterator<Item = (Subject, &'a Fact, &'a Value)>,
) -> BTreeSet<SeatId> {
    let mut seats = BTreeSet::new();
    for (about, fact, value) in announced {
        if let (Subject::Seat(seat), true) = (about, *fact == DROP_IN_ROLE) {
            if value.as_name().is_some() {
                seats.insert(seat);
            } else {
                seats.remove(&seat);
            }
        }
    }
    seats
}

/// The seat truth fact holding the category of the role a seat was dealt, as the pack names it.
/// End checks count it, and abilities read it as the seat's `category` facet. The Narrator's list
/// of facts leaves it out, because the role already says it.
pub const CATEGORY: Fact = Fact(name!("category"));
/// The seat truth fact naming a role the seat believes it holds but doesn't. The language gives
/// the seat that role's abilities, always malfunctioning, and the night order wakes it with that
/// role. Nobody but the Narrator sees it.
pub const BELIEVES: Fact = Fact(store::BELIEVES);
/// The game fact listing the roles shown as bluffs. Truth only, and told to the seats shown them.
pub const BLUFFS: Fact = Fact(name!("bluffs"));
/// The public game fact announcing the setup's role list, in order. It's the whole pool, which
/// can be larger than what's dealt.
pub const ROLE_LIST: Fact = Fact(store::ROLE_LIST);

/// Truth only: the Narrator's view of the deal. Data: `{redraws}`.
pub const DEAL_DRAWN: Name = name!("deal-drawn");
/// Truth only: what's wrong with the deal under review, as a list of problems.
pub const DEAL_PROBLEMS: Name = name!("deal-problems");
/// Truth only: the Narrator picked which count change a role applies. Data: `{role, option}`.
pub const ADJUSTMENT_PICKED: Name = name!("adjustment-picked");
/// Public: every player has been told their role.
pub const ROLES_REVEALED: Name = name!("roles-revealed");
/// The confirming seat only: it has seen its role.
pub const ROLE_SEEN: Name = name!("role-seen");
/// Public: every player has confirmed.
pub const ALL_SEEN: Name = name!("all-seen");
/// Public: the setup can't be dealt. Data: the reason's name. The reasons come only from the
/// public setup, never from a draw.
pub const SETUP_FAILED: Name = name!("setup-failed");

/// The timer for reading roles, when the settings give it one.
pub const READING_TIMER: DeadlineId = DeadlineId(name!("reading-timer"));

// Bookkeeping the module keeps in the truth layer, where only truth viewers can read it.
const STAGE: Fact = Fact(name!("setup-stage"));
const FIXED: Fact = Fact(name!("setup-fixed"));
const SEEN: Fact = Fact(name!("setup-seen"));
const PICKS: Fact = Fact(name!("setup-picks"));
// What the Narrator picked during review, used at the reveal if it still fits the deal.
const CHOSEN_BELIEF: Fact = Fact(name!("setup-belief"));
const CHOSEN_BLUFFS: Fact = Fact(name!("setup-bluffs"));
const CHOSEN_MARKS: Fact = Fact(name!("setup-marks"));
const REVEALED: Name = name!("revealed");
const DEAL: Name = name!("deal");
const REVIEW: Name = name!("review");

/// How roles reach seats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Method {
    Random,
    ByHand,
}

#[derive(Debug, Clone, Copy)]
struct Settings {
    method: Method,
    review: bool,
    seconds: Option<u32>,
}

impl Settings {
    fn parse(settings: &Value) -> Result<Self, SettingsError> {
        let f = Fields::new(settings, &[DEAL, REVIEW, SECONDS])?;
        let method = f.choice(
            &DEAL,
            &[
                (name!("random"), Method::Random),
                (name!("by-hand"), Method::ByHand),
            ],
            Method::Random,
        )?;
        let review = f.flag(&REVIEW, false)?;
        if method == Method::ByHand && !review {
            return Err(SettingsError::Needs(DEAL, REVIEW));
        }
        Ok(Self {
            method,
            review,
            seconds: f.seconds()?,
        })
    }
}

impl Settings {
    /// The timer that starts as roles are revealed.
    fn timer(&self) -> Option<Event> {
        self.seconds.map(|s| set_timer(SETUP, READING_TIMER, s))
    }
}

/// What a seat is told at the reveal: the truth, as it stands.
fn look(value: Value) -> Look {
    Look {
        truth: value.clone(),
        shown: value,
        chosen_by: Chooser::Truth,
    }
}

/// Tells `seat` a fact about `about`.
fn told(seat: SeatId, about: SeatId, fact: Fact, value: Value) -> Event {
    Event::Told {
        seat,
        about: Subject::Seat(about),
        fact,
        look: look(value),
    }
}

/// A role named in a command's arguments, which must be in the role list.
fn role_arg(command: &Command, key: &Name) -> Result<RoleId, Refusal> {
    command
        .args
        .get(key)
        .and_then(Value::as_name)
        .map(|n| RoleId(n.clone()))
        .ok_or(Refusal(name!("unknown-role")))
}

/// The reason a game with these settings can't be dealt.
fn reason(error: &SettingsError) -> Name {
    match error {
        SettingsError::Needs(..) => name!("hand-deal-needs-review"),
        _ => name!("bad-settings"),
    }
}

/// Deals a setup's roles and reveals them. See the [module docs](self).
#[derive(Debug, Clone)]
pub struct SetupModule {
    config: SetupConfig,
    leanings: Leanings,
}

impl SetupModule {
    /// A setup module for this configuration.
    ///
    /// # Errors
    ///
    /// Returns every problem with the configuration.
    pub fn new(config: SetupConfig) -> Result<Self, Vec<ConfigError>> {
        config.check()?;
        Ok(Self {
            config,
            leanings: Leanings::default(),
        })
    }

    /// Dealing at random gives seats these roles less often, and the Narrator is told who has one
    /// they'd rather not. Players never are.
    #[must_use]
    pub fn leaning(mut self, leanings: Leanings) -> Self {
        self.leanings = leanings;
        self
    }

    /// The configuration.
    #[must_use]
    pub fn config(&self) -> &SetupConfig {
        &self.config
    }

    fn assigned(state: &GameState) -> BTreeMap<SeatId, RoleId> {
        state
            .seats
            .iter()
            .filter_map(|seat| {
                let role = state.truth.get(Subject::Seat(*seat), &ROLE)?.as_name()?;
                Some((*seat, RoleId(role.clone())))
            })
            .collect()
    }

    fn picks(state: &GameState) -> Picks {
        state
            .truth
            .get(Subject::Game, &PICKS)
            .map_or_else(Picks::new, Self::picks_from)
    }

    fn picks_from(value: &Value) -> Picks {
        value
            .as_map()
            .into_iter()
            .flatten()
            .filter_map(|(role, option)| {
                let option = usize::try_from(option.as_int()?).ok()?;
                Some((RoleId(role.clone()), option))
            })
            .collect()
    }

    fn picks_value(picks: &Picks) -> Value {
        Value::Map(
            picks
                .iter()
                .map(|(role, option)| {
                    let option = i64::try_from(*option).unwrap_or(i64::MAX);
                    (role.0.clone(), Value::Int(option))
                })
                .collect(),
        )
    }

    fn set_picks(picks: &Picks) -> Event {
        Event::TruthSet {
            subject: Subject::Game,
            fact: PICKS,
            value: Self::picks_value(picks),
        }
    }

    fn seat_flag(state: &GameState, seat: SeatId, fact: &Fact) -> bool {
        state
            .truth
            .get(Subject::Seat(seat), fact)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    fn stage(state: &GameState) -> Option<&Name> {
        state.truth.get(Subject::Game, &STAGE)?.as_name()
    }

    fn set_role(&self, seat: SeatId, role: &RoleId, events: &mut Vec<Event>) {
        events.push(Event::TruthSet {
            subject: Subject::Seat(seat),
            fact: ROLE,
            value: Value::Name(role.0.clone()),
        });
        if let Some(def) = self.config.role(role) {
            events.push(Event::TruthSet {
                subject: Subject::Seat(seat),
                fact: TEAM,
                value: Value::Name(def.team.0.clone()),
            });
            events.push(Event::TruthSet {
                subject: Subject::Seat(seat),
                fact: CATEGORY,
                value: Value::Name(def.category.0.clone()),
            });
        }
    }

    fn module_event(name: Name, data: Value, visibility: Visibility) -> Event {
        event(SETUP, name, data, visibility)
    }

    fn failed(reason: Name) -> Event {
        Self::module_event(SETUP_FAILED, Value::Name(reason), Visibility::Public)
    }

    fn set_stage(stage: Name) -> Event {
        set_game(STAGE, Value::Name(stage))
    }

    fn drawn(&self, dealt: &deal::Dealt, events: &mut Vec<Event>) {
        for (seat, role) in &dealt.roles {
            self.set_role(*seat, role, events);
        }
        events.push(Self::set_picks(&dealt.picks));
        let data = BTreeMap::from([
            (name!("redraws"), Value::Int(i64::from(dealt.redraws))),
            (name!("picks"), Self::picks_value(&dealt.picks)),
        ]);
        events.push(Self::module_event(
            DEAL_DRAWN,
            Value::Map(data),
            Visibility::TruthOnly,
        ));
    }

    /// The problems with the deal as it will stand once `pending` is applied.
    fn problems_event(&self, state: &GameState, pending: &[Event]) -> Event {
        let mut roles = Self::assigned(state);
        let mut picks = Self::picks(state);
        for event in pending {
            match event {
                Event::TruthSet {
                    subject: Subject::Seat(seat),
                    fact,
                    value: Value::Name(role),
                } if fact == &ROLE => {
                    roles.insert(*seat, RoleId(role.clone()));
                }
                Event::TruthSet {
                    subject: Subject::Game,
                    fact,
                    value,
                } if fact == &PICKS => picks = Self::picks_from(value),
                _ => {}
            }
        }
        let problems = deal::problems(&self.config, &state.seats, &roles, &picks);
        Self::module_event(
            DEAL_PROBLEMS,
            Value::List(
                problems
                    .iter()
                    .map(super::problem::Problem::to_value)
                    .collect(),
            ),
            Visibility::TruthOnly,
        )
    }

    /// What each believing seat believes, and the bluffs. Beliefs come first, avoiding the
    /// Narrator's bluffs where they can; bluffs then avoid beliefs, and one a seat came to
    /// believe is drawn again.
    fn settle(
        &self,
        state: &GameState,
        roles: &BTreeMap<SeatId, RoleId>,
        rng: &mut DetRng,
    ) -> (BTreeMap<SeatId, RoleId>, Vec<RoleId>) {
        let chosen = Self::chosen(state);
        let beliefs = knowledge::beliefs(
            &self.config,
            roles,
            &chosen.beliefs,
            chosen.bluffs.as_deref().unwrap_or_default(),
            rng,
        );
        let believed: BTreeSet<RoleId> = beliefs.values().cloned().collect();
        let bluffs = knowledge::bluffs(
            &self.config,
            roles,
            chosen.bluffs.as_deref(),
            &believed,
            rng,
        );
        (beliefs, bluffs)
    }

    /// The roles the Narrator gave by hand.
    /// What the Narrator has picked so far for beliefs, bluffs and marks.
    fn chosen(state: &GameState) -> Chosen {
        let names = |value: &Value| -> Option<Vec<RoleId>> {
            // One pick arrives alone, several as a list.
            match value {
                Value::Name(name) => Some(vec![RoleId(name.clone())]),
                Value::List(list) => Some(
                    list.iter()
                        .filter_map(Value::as_name)
                        .map(|n| RoleId(n.clone()))
                        .collect(),
                ),
                _ => None,
            }
        };
        Chosen {
            beliefs: state
                .seats
                .iter()
                .filter_map(|seat| {
                    let role = state.truth.get(Subject::Seat(*seat), &CHOSEN_BELIEF)?;
                    Some((*seat, RoleId(role.as_name()?.clone())))
                })
                .collect(),
            bluffs: state
                .truth
                .get(Subject::Game, &CHOSEN_BLUFFS)
                .and_then(names),
            marks: state
                .truth
                .get(Subject::Game, &CHOSEN_MARKS)
                .and_then(Value::as_map)
                .into_iter()
                .flatten()
                .filter_map(|(kind, seat)| Some((kind.clone(), seat.as_seat()?)))
                .collect(),
        }
    }

    fn fixed(state: &GameState) -> BTreeMap<SeatId, RoleId> {
        let mut roles = Self::assigned(state);
        roles.retain(|seat, _| Self::seat_flag(state, *seat, &FIXED));
        roles
    }

    fn failure_reason(error: &DealError) -> Name {
        match error {
            DealError::Draw(DrawError::NoCountRow(_)) | DealError::TooManySeats => {
                name!("no-count-for-players")
            }
            DealError::Draw(DrawError::UnknownRole(_) | DrawError::NothingFits) => {
                name!("no-composition-fits")
            }
            DealError::SeatRulesUnmet | DealError::UnknownSeat(_) => name!("seat-rules-unmet"),
        }
    }

    fn handle_seen(state: &GameState, seat: SeatId) -> Result<Vec<Event>, Refusal> {
        if Self::stage(state) != Some(&REVEALED) {
            return Err(Refusal(name!("not-revealed")));
        }
        if Self::seat_flag(state, seat, &SEEN) {
            return Err(Refusal(name!("already-seen")));
        }
        let mut events = vec![
            Event::TruthSet {
                subject: Subject::Seat(seat),
                fact: SEEN,
                value: Value::Bool(true),
            },
            Self::module_event(ROLE_SEEN, Value::Unit, Visibility::seat(seat)),
        ];
        let everyone = state
            .seats
            .iter()
            .all(|s| *s == seat || Self::seat_flag(state, *s, &SEEN));
        if everyone {
            events.extend(end_timer(state, SETUP, READING_TIMER));
            events.push(Self::module_event(
                ALL_SEEN,
                Value::Unit,
                Visibility::Public,
            ));
        }
        Ok(events)
    }
}

impl Module for SetupModule {
    fn id(&self) -> ModuleId {
        SETUP
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![
            EventDecl::new(DEAL_DRAWN, VisibilityClass::TruthOnly),
            EventDecl::new(DEAL_PROBLEMS, VisibilityClass::TruthOnly),
            EventDecl::new(ADJUSTMENT_PICKED, VisibilityClass::TruthOnly),
            EventDecl::new(ROLES_REVEALED, VisibilityClass::Public),
            EventDecl::new(ROLE_SEEN, VisibilityClass::Seats),
            EventDecl::new(ALL_SEEN, VisibilityClass::Public),
            EventDecl::new(SETUP_FAILED, VisibilityClass::Public),
        ]
    }

    fn waits_for_answers(&self) -> bool {
        true
    }

    fn check_settings(&self, _: &PhaseId, settings: &Value) -> Result<(), String> {
        Settings::parse(settings)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn unattended(&self, settings: &Value) -> Unattended {
        match Settings::parse(settings) {
            Ok(s) if s.review => {
                Unattended::NeedsNarrator("the Narrator reviews the deal".to_owned())
            }
            Ok(s) if s.seconds.is_some() => Unattended::Ends(vec![ALL_SEEN, SETUP_FAILED]),
            _ => Unattended::Waits,
        }
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, rng: &mut DetRng) -> Vec<Event> {
        let mut events = vec![Event::Announced {
            about: Subject::Game,
            fact: ROLE_LIST,
            value: Value::List(
                self.config
                    .roles
                    .iter()
                    .map(|r| Value::Name(r.id.0.clone()))
                    .collect(),
            ),
        }];
        let settings = match Settings::parse(ctx.settings) {
            Ok(settings) => settings,
            Err(error) => {
                events.push(Self::failed(reason(&error)));
                return events;
            }
        };
        let seats = &ctx.state.seats;
        let players = u16::try_from(seats.len()).unwrap_or(u16::MAX);
        if self.config.counts.row(players).is_none() {
            events.push(Self::failed(name!("no-count-for-players")));
            return events;
        }
        match settings.method {
            Method::Random => {
                match deal::deal(
                    &self.config,
                    seats,
                    &BTreeMap::new(),
                    &Picks::new(),
                    &self.leanings,
                    rng,
                ) {
                    Ok(dealt) => {
                        self.drawn(&dealt, &mut events);
                        if settings.review {
                            events.push(Self::set_stage(REVIEW));
                            events.push(self.problems_event(ctx.state, &events));
                        } else {
                            events.extend(self.reveal(ctx.state, &dealt.roles, rng));
                            events.extend(settings.timer());
                        }
                    }
                    Err(error) => events.push(Self::failed(Self::failure_reason(&error))),
                }
            }
            Method::ByHand => {
                events.push(Self::set_stage(REVIEW));
                events.push(self.problems_event(ctx.state, &events));
            }
        }
        events
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        match (&command.actor, command.action.as_str()) {
            (Actor::Facilitator, "seen") => {
                let seat = command
                    .args
                    .get(&name!("seat"))
                    .and_then(Value::as_seat)
                    .filter(|s| ctx.state.has_seat(*s))
                    .ok_or(Refusal(name!("bad-seat")))?;
                Self::handle_seen(ctx.state, seat)
            }
            (Actor::Facilitator, _) => {
                let mut events = self.handle_facilitator(ctx, command, rng)?;
                if command.action.as_str() == "reveal" {
                    let settings = Settings::parse(ctx.settings);
                    events.extend(settings.ok().and_then(|s| s.timer()));
                }
                Ok(events)
            }
            (Actor::Seat(seat), "seen") => Self::handle_seen(ctx.state, *seat),
            (Actor::Seat(_) | Actor::Host | Actor::Policy(_), _) => {
                Err(Refusal(name!("not-allowed")))
            }
        }
    }

    fn on_deadline(
        &self,
        ctx: &ModuleContext<'_>,
        deadline: &DeadlineId,
        _: &mut DetRng,
    ) -> Vec<Event> {
        let all_seen = || {
            let seats = ctx.state.seats.iter();
            seats
                .into_iter()
                .all(|s| Self::seat_flag(ctx.state, *s, &SEEN))
        };
        if *deadline != READING_TIMER || Self::stage(ctx.state) != Some(&REVEALED) || all_seen() {
            return Vec::new();
        }
        vec![Self::module_event(
            ALL_SEEN,
            Value::Unit,
            Visibility::Public,
        )]
    }

    fn table(&self, view: &PublicView, _settings: &Value) -> TableParts {
        screen::table(view)
    }

    fn prompts(&self, view: &SeatView, _settings: &Value) -> Vec<Offer> {
        screen::prompts(view)
    }

    fn narrator(&self, state: &GameState, _view: &PublicView, _settings: &Value) -> NarratorParts {
        if Self::stage(state) != Some(&REVIEW) {
            return NarratorParts::default();
        }
        let (dealt, fixed) = (Self::assigned(state), Self::fixed(state));
        let (picks, chosen) = (Self::picks(state), Self::chosen(state));
        let mut parts = screen::review(&self.config, &state.seats, &dealt, &fixed, &picks, &chosen);
        parts
            .warnings
            .extend(screen::unwished(&dealt, &self.leanings.unwished));
        parts
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        screen::story(name, data)
    }

    fn aside(&self, name: &Name, data: &Value) -> Option<Text> {
        let times = data.as_map()?.get(&name!("redraws"))?;
        let again = *name == DEAL_DRAWN && times.as_int()? > 0;
        again.then(|| Text::new("drawn-again").with(name!("times"), times))
    }

    fn working_facts(&self) -> Vec<Fact> {
        // A seat's category follows from its role, which the Narrator already sees.
        vec![
            FIXED,
            SEEN,
            PICKS,
            CATEGORY,
            CHOSEN_BELIEF,
            CHOSEN_BLUFFS,
            CHOSEN_MARKS,
        ]
    }
}
