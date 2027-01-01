//! Running abilities: the public entry points, firing, cascades and their budget.
//!
//! [`resolve`] is a pure function of the rules, the state, what the host passes in and the
//! random stream. A choice nobody has made yet stops the run with a [`Prompt`]; the host logs
//! the answer as an input and runs again with it in [`Choices`]. Because the run is pure, the
//! second run reaches the same point and carries on.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::event::Event;
use crate::id::{BatchIndex, Fact, Name, PhaseId, SeatId};
use crate::layers::Subject;
use crate::rng::DetRng;
use crate::state::{ApplyError, GameState};
use crate::value::Value;
use crate::visibility::Visibility;

use super::ast::Victim;
use super::ast::{Ability, Borrowed, Edge, Pick, Trigger};
use super::events::{self, ABILITIES};
use super::rules::{Rules, StateScope};
use super::store::{self, Boundary};

mod body;
mod cascade;
mod held;
mod later;
mod limits;
mod scripts;
mod turns;

use held::copies;
pub use held::{Held, Origin, held};
use scripts::ScriptsRun;

/// The most abilities one resolution may fire, intercepts included. Past this the chain is
/// stopped and logged ([ADR 0007](../../../../../docs/adr/0007-ability-language.md)).
pub const CASCADE_BUDGET: usize = 64;

/// The deepest pending events may nest: an intercept whose body raises an event that another
/// intercept sees, and so on. Past this the chain is stopped as if the budget had run out, so a
/// chain can't exhaust the stack on a phone.
pub const MAX_NESTING: usize = 8;

/// What the host passes in.
#[derive(Debug, Clone, Copy)]
pub struct Host<'a> {
    /// The rules.
    pub rules: &'a Rules,
    /// Every event before this resolution, oldest first, for the `log` selector.
    pub history: &'a [Event],
    /// Phase counters, such as `night` (the current night's number), `day` and `phase` (phases
    /// entered so far). Abilities read them as game variables. Occurrences, use limits, memos
    /// and `after` all count with them, so a host keeps `phase` and one counter per phase.
    pub counters: &'a BTreeMap<Name, i64>,
    /// Choices made so far.
    pub choices: &'a Choices,
    /// Whether to ask people or use defaults.
    pub prompts: Prompts,
    /// Whether the game has a Narrator. Without one, the Narrator's choices use defaults.
    pub facilitator: bool,
    /// The batch being produced.
    pub at: BatchIndex,
}

/// Whether choices nobody has made are asked for or defaulted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Prompts {
    /// Ask.
    Ask,
    /// Use each choice's default, as an unattended table does.
    Defaults,
    /// Ask only the Narrator, if the game has one, and use the defaults for everyone else. A host
    /// that has already put the players' answers in [`Choices`] uses it to find what the Narrator
    /// still has to decide.
    Narrator,
}

/// What sets abilities off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fire {
    /// A phase boundary. Phase abilities and due `after` bodies run, in order.
    Phase {
        /// The phase.
        phase: PhaseId,
        /// Which boundary.
        edge: Edge,
    },
    /// A seat activates an ability.
    Act {
        /// The seat.
        seat: SeatId,
        /// The ability.
        ability: Name,
        /// Whether it runs even if the seat is dead in the truth. A host asking what a seat may
        /// use sets it for a seat the table thinks is alive, since what a seat is offered comes
        /// from what's public ([ADR 0040](../../../../../docs/adr/0040-shown-alive-and-hidden-deaths.md)).
        even_if_dead: bool,
    },
    /// The host's turn order reaches a seat's ability. It runs if it's an `act` or `phase`
    /// ability for the current phase, and does nothing if its guard or limit says so.
    Turn {
        /// The seat.
        seat: SeatId,
        /// The ability.
        ability: Name,
        /// Whether it runs even if the seat is dead, such as one killed earlier the same night
        /// that doesn't know it yet.
        even_if_dead: bool,
        /// Which of the seat's copies of the ability runs, counting from 0 in the order of
        /// [`held`]. A seat holds more than one only when the ability's copies each run.
        copy: usize,
        /// Whether this is the seat's own first night as the ability's role, which it's owed
        /// after gaining the role mid-game: an ability that runs on the first night runs too.
        first: bool,
    },
    /// The host's turn order reaches one of the game's own abilities, such as a rule the night
    /// runs (ADR 0032). It runs if it's an `act` ability for the current phase. Its picks by
    /// `me` ask the Narrator, as the game has no seat.
    GameTurn {
        /// The ability, one of the rules' `game-abilities`.
        ability: Name,
    },
    /// Events another module committed. Abilities listening to them run.
    Events(Vec<Event>),
    /// An event another module is about to commit. Intercepts may cancel or rewrite it.
    Pending {
        /// The event's name.
        event: Name,
        /// Its data.
        data: Value,
    },
    /// The table puts a seat to death, such as by a vote. No ability did it, so nothing defends
    /// against it, but intercepts may stop it and abilities react as to any death.
    Death {
        /// The seat.
        victim: SeatId,
        /// Why, such as [`EXECUTION`](events::EXECUTION).
        cause: Name,
    },
    /// Records that expire at a boundary are removed.
    Expire(Boundary),
}

/// A choice point, located in a run. Stable across reruns of the same run.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct ChoiceKey {
    /// The ability.
    pub ability: Name,
    /// The seat holding it, or none for the game.
    pub holder: Option<SeatId>,
    /// Which firing in this resolution, from 0.
    pub fire: u32,
    /// The pick's position in the body, with loop iterations.
    pub site: Vec<u32>,
    /// For a pick every member makes, which member.
    pub member: Option<SeatId>,
}

/// Choices made so far.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Choices(pub BTreeMap<ChoiceKey, Value>);

/// Who is asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Asked {
    /// A seat.
    Seat(SeatId),
    /// A team, collectively.
    Team(Value),
    /// The Narrator.
    Facilitator,
}

/// A choice the run is waiting for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Prompt {
    /// Where the answer goes in [`Choices`].
    pub key: ChoiceKey,
    /// Who is asked.
    pub asked: Asked,
    /// The kind of prompt.
    pub kind: super::ast::PromptKind,
    /// What can be chosen, in canonical order.
    pub options: Vec<Value>,
    /// How many to choose.
    pub n: u32,
    /// Whether choosing nothing is allowed.
    pub optional: bool,
    /// Whether the Narrator may answer instead.
    pub fac_may_override: bool,
    /// For `judge`'s prompt alone, whether the Narrator writes a note as they say it's done.
    pub note: Option<super::ast::Note>,
    /// For an answer to give a player, the true one, for the Narrator to see as they choose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truth: Option<Value>,
    /// For an answer to give a player, what has already been said about the same thing, as hints.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub earlier: Vec<Earlier>,
    /// What the pick's default would choose if nobody were asked, such as a seeded random draw,
    /// for a host to fill in for whoever is asked. Working it out doesn't move the random stream
    /// on.
    #[serde(default = "nothing")]
    pub default: Value,
}

/// A prompt stored before it carried its default reads as having none.
fn nothing() -> Value {
    Value::Unit
}

/// What someone was last told about the fact a question is about
/// ([ADR 0074](../../../../../docs/adr/0074-hints-for-the-narrator.md)).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Earlier {
    /// Who was told, or `None` for the whole table.
    pub seat: Option<SeatId>,
    /// What they were told, which may not be true.
    pub value: Value,
}

/// What a resolution produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// It finished.
    Done(Done),
    /// It needs a choice first. Nothing is committed.
    Asks(Box<Prompt>),
}

/// A finished resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    /// The events, in order. Applying them to the starting state gives the state the run ended
    /// in.
    pub events: Vec<Event>,
    /// For [`Fire::Pending`], the event's data after intercepts, or `None` if one cancelled it.
    pub pending: Option<Value>,
    /// Abilities fired, intercepts included.
    pub fired: usize,
    /// Whether the cascade budget stopped a chain.
    pub stopped: bool,
}

/// Why abilities couldn't run. These are faults in a pack or a host, or a bad answer to a
/// prompt, which the host refuses.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LangError {
    /// A value had the wrong type.
    #[error("expected {0}")]
    Type(&'static str),
    /// An ability isn't in the rules.
    #[error("there's no ability {0}")]
    UnknownAbility(Name),
    /// A table isn't declared.
    #[error("there's no table {0}")]
    UnknownTable(Name),
    /// A channel isn't declared.
    #[error("there's no channel {0}")]
    UnknownChannel(Name),
    /// A variable isn't bound.
    #[error("{0} isn't bound")]
    Unbound(Name),
    /// The seat doesn't hold the ability, or it can't be used now.
    #[error("{0} can't be used now")]
    NotUsable(Name),
    /// An answer isn't among the options.
    #[error("that answer isn't allowed")]
    BadChoice(Box<ChoiceKey>),
    /// `cancel` or `rewrite` ran with no pending event.
    #[error("nothing to cancel or rewrite")]
    NothingPending,
    /// A stored position doesn't match the ability any more.
    #[error("{0} has no step at that position")]
    BadSite(Name),
    /// An event didn't fit the state.
    #[error(transparent)]
    Apply(#[from] ApplyError),
}

/// Resolves what `fire` sets off.
///
/// # Errors
///
/// Returns a [`LangError`] for a fault in the rules, or a bad answer in `host.choices`.
pub fn resolve(
    host: &Host<'_>,
    state: &GameState,
    fire: &Fire,
    rng: &mut DetRng,
) -> Result<Resolution, LangError> {
    let mut run = Run::new(host, state, rng.clone());
    let pending = match run.fire(fire) {
        Ok(pending) => pending,
        Err(Stop::Ask(prompt)) => return Ok(Resolution::Asks(prompt)),
        Err(Stop::Error(e)) => return Err(e),
    };
    run.log_failed_scripts()?;
    *rng = run.rng;
    Ok(Resolution::Done(Done {
        events: run.events,
        pending,
        fired: run.fired_count,
        stopped: run.stopped,
    }))
}

/// Answers a query that statics contribute to, such as `defence` or `vote-weight`, for a
/// module's rules. Modules read the truth, so presentations don't apply here.
///
/// # Errors
///
/// Returns a [`LangError`] for a fault in the rules.
pub fn query(
    host: &Host<'_>,
    state: &GameState,
    query: &Name,
    args: Vec<Value>,
) -> Result<Value, LangError> {
    // Queries are pure expressions and never choose, so the random stream is never read.
    let run = Run::new(
        host,
        state,
        DetRng::for_batch(&crate::rng::Seed::from_u64(0), host.at),
    );
    run.query(query, &Value::List(args), None)
        .map_err(|stop| match stop {
            Stop::Error(e) => e,
            Stop::Ask(prompt) => LangError::BadChoice(Box::new(prompt.key)),
        })
}

/// What the rules and abilities say of a channel, besides [who's in it](super::rules::Who) by what
/// they've been shown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChannelSeats {
    /// Its members by its declared set, and those an ability added.
    pub members: Vec<SeatId>,
    /// Members an ability made anonymous.
    pub anonymous: Vec<SeatId>,
}

/// Who the rules and abilities put in a channel now, or `None` if an ability has closed it.
///
/// # Errors
///
/// Returns a [`LangError`] for a fault in the rules.
pub fn channel_seats(
    host: &Host<'_>,
    state: &GameState,
    channel: &Name,
) -> Result<Option<ChannelSeats>, LangError> {
    let all = store::map(state, Subject::Game, &store::CHANNELS);
    let changed = all.get(channel);
    let open = changed.is_none_or(|c| store::field(c, &store::F_OPEN).as_bool() == Some(true));
    // A set never chooses, so the random stream is never read.
    let run = Run::new(
        host,
        state,
        DetRng::for_batch(&crate::rng::Seed::from_u64(0), host.at),
    );
    let members = run.channel_members(channel).map_err(|stop| match stop {
        Stop::Error(e) => e,
        Stop::Ask(prompt) => LangError::BadChoice(Box::new(prompt.key)),
    })?;
    let anonymous = changed.map(|c| store::field(c, &store::F_ANONYMOUS).clone());
    Ok(open.then(|| ChannelSeats {
        members,
        anonymous: anonymous
            .as_ref()
            .and_then(Value::as_list)
            .into_iter()
            .flatten()
            .filter_map(Value::as_seat)
            .collect(),
    }))
}

/// Who holds an ability copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Holder {
    Game,
    Seat(SeatId),
}

impl Holder {
    pub(crate) fn seat(self) -> Option<SeatId> {
        match self {
            Self::Game => None,
            Self::Seat(s) => Some(s),
        }
    }
}

/// One held copy of an ability.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Copy {
    pub(crate) ability: Name,
    pub(crate) holder: Holder,
    pub(crate) source: Option<SeatId>,
    pub(crate) team: Option<Value>,
    pub(crate) borrowed: Option<Borrowed>,
    /// Held only in the holder's belief: the role it was told it holds. It always malfunctions.
    pub(crate) believed: bool,
    /// Granted, copied or taken, on top of the holder's role.
    pub(crate) granted: bool,
    /// Granted after the first night, and owed one: at its next turn, what runs on the first
    /// night runs too.
    pub(crate) owed: bool,
}

/// The context one ability runs in.
#[derive(Debug, Clone)]
pub(crate) struct Frame {
    pub(crate) ability: Name,
    pub(crate) holder: Holder,
    pub(crate) me: Option<SeatId>,
    pub(crate) src: Option<SeatId>,
    pub(crate) team: Option<Value>,
    pub(crate) env: BTreeMap<Name, Value>,
    pub(crate) event: Value,
    pub(crate) args: Value,
    pub(crate) healthy: bool,
    pub(crate) used: bool,
    pub(crate) fire: u32,
    pub(crate) site: Vec<u32>,
    pub(crate) pending: Option<usize>,
    /// Statics in layer k read only contributions below k.
    pub(crate) cap: Option<i64>,
    /// Reads use the true lens, to work out the true value of a `tell`.
    pub(crate) force_true: bool,
}

/// Why a run stopped early.
#[derive(Debug)]
pub(crate) enum Stop {
    Ask(Box<Prompt>),
    Error(LangError),
}

impl From<LangError> for Stop {
    fn from(e: LangError) -> Self {
        Self::Error(e)
    }
}

impl From<ApplyError> for Stop {
    fn from(e: ApplyError) -> Self {
        Self::Error(e.into())
    }
}

pub(crate) type Flow<T = ()> = Result<T, Stop>;

/// A pending event while intercepts see it.
#[derive(Debug, Clone)]
pub(crate) struct Pending {
    pub(crate) data: Value,
    pub(crate) cancelled: bool,
}

/// The working state of one resolution.
#[derive(Debug, Clone)]
pub(crate) struct Run<'h> {
    pub(crate) host: Host<'h>,
    pub(crate) rules: &'h Rules,
    pub(crate) state: GameState,
    pub(crate) events: Vec<Event>,
    pub(crate) rng: DetRng,
    pub(crate) pending: Vec<Pending>,
    pending_ids: u32,
    dispatched: usize,
    fired: BTreeSet<(Name, Holder, usize)>,
    intercepted: BTreeSet<(Name, Holder, u32)>,
    pub(crate) fired_count: usize,
    fires: u32,
    pub(crate) stopped: bool,
    /// A healthy rerun of a malfunctioning ability, to see if the result differs.
    pub(crate) dry: bool,
    pub(crate) memo: BTreeMap<(Name, Option<SeatId>, Vec<u32>), Value>,
    scripts: RefCell<ScriptsRun>,
}

impl<'h> Run<'h> {
    pub(crate) fn new(host: &Host<'h>, state: &GameState, rng: DetRng) -> Self {
        Self {
            host: *host,
            rules: host.rules,
            state: state.clone(),
            events: Vec::new(),
            rng,
            pending: Vec::new(),
            pending_ids: 0,
            dispatched: 0,
            fired: BTreeSet::new(),
            intercepted: BTreeSet::new(),
            fired_count: 0,
            fires: 0,
            stopped: false,
            dry: false,
            memo: BTreeMap::new(),
            scripts: RefCell::default(),
        }
    }

    /// Applies and records an event.
    pub(crate) fn commit(&mut self, event: Event) -> Flow {
        self.state.apply(&event, self.host.at)?;
        self.events.push(event);
        Ok(())
    }

    /// Writes a fact.
    pub(crate) fn write(&mut self, subject: Subject, fact: &Name, value: Value) -> Flow {
        self.commit(Event::TruthSet {
            subject,
            fact: Fact(fact.clone()),
            value,
        })
    }

    /// Raises a language or pack event.
    pub(crate) fn raise(&mut self, name: Name, data: Value, visibility: Visibility) -> Flow {
        self.commit(Event::Module {
            module: ABILITIES,
            name,
            data,
            visibility,
        })
    }

    pub(crate) fn counter(&self, name: &str) -> i64 {
        self.host
            .counters
            .iter()
            .find(|(k, _)| k.as_str() == name)
            .map_or(0, |(_, v)| *v)
    }

    fn current_phase(&self) -> Option<PhaseId> {
        self.state.phase.current().cloned()
    }

    /// Every ability copy held now: the game's, then each seat's role abilities, the abilities of
    /// the role it believes it holds, and granted copies, in seat order.
    pub(crate) fn copies(&self) -> Vec<Copy> {
        copies(self.rules, &self.state)
    }

    /// Whether a seat holds an ability now.
    pub(crate) fn holds(&self, seat: SeatId, ability: &Name) -> bool {
        self.copies()
            .iter()
            .any(|c| c.holder == Holder::Seat(seat) && &c.ability == ability)
    }

    /// The ability as it applies now, with any override whose condition holds.
    fn effective(&self, ability: &Ability, frame: &Frame) -> Result<Ability, Stop> {
        let mut out = ability.clone();
        for o in &self.rules.overrides {
            if o.ability == ability.id && self.test(frame, None, &o.when)? {
                o.patch.apply(&mut out);
            }
        }
        Ok(out)
    }

    pub(crate) fn frame(&self, copy: &Copy, ability: &Ability) -> Frame {
        let borrowed = copy.borrowed.unwrap_or(ability.signature.borrowed);
        let me = match borrowed {
            Borrowed::AsHolder => copy.holder.seat(),
            Borrowed::AsSource => copy.source.or(copy.holder.seat()),
        };
        Frame {
            ability: ability.id.clone(),
            holder: copy.holder,
            me,
            src: copy.source.or(copy.holder.seat()),
            team: copy.team.clone(),
            env: BTreeMap::new(),
            event: Value::Unit,
            args: Value::Unit,
            healthy: true,
            used: false,
            fire: self.fires,
            site: Vec::new(),
            pending: None,
            cap: None,
            force_true: false,
        }
    }

    fn fire(&mut self, fire: &Fire) -> Flow<Option<Value>> {
        let mut pending = None;
        match fire {
            Fire::Phase { phase, edge } => {
                if *edge == Edge::Start {
                    self.expire(&Boundary::Start(phase.clone()))?;
                }
                self.run_phase(phase, edge)?;
                if *edge == Edge::End {
                    self.expire(&Boundary::PhaseEnd)?;
                }
            }
            Fire::Act {
                seat,
                ability,
                even_if_dead,
            } => self.act(*seat, ability, *even_if_dead)?,
            Fire::Turn {
                seat,
                ability,
                even_if_dead,
                copy,
                first,
            } => self.turn(*seat, ability, *even_if_dead, *copy, *first)?,
            Fire::GameTurn { ability } => self.game_turn(ability)?,
            Fire::Events(list) => {
                // Treat them as if they had just been committed here, without applying them
                // again: the host has already.
                let start = self.events.len();
                self.events.extend(list.iter().cloned());
                self.dispatched = start;
            }
            Fire::Pending { event, data } => {
                let frame = self.game_frame();
                pending = self.intercept(&frame, event, data.clone())?;
            }
            Fire::Death { victim, cause } => self.put_to_death(*victim, cause)?,
            Fire::Expire(boundary) => self.expire(boundary)?,
        }
        self.cascade()?;
        if let Fire::Events(list) = fire {
            // The host's events were only borrowed for dispatch: they're already committed.
            self.events.drain(..list.len());
        }
        Ok(pending)
    }

    pub(crate) fn game_frame(&self) -> Frame {
        Frame {
            ability: crate::name!("game"),
            holder: Holder::Game,
            me: None,
            src: None,
            team: None,
            env: BTreeMap::new(),
            event: Value::Unit,
            args: Value::Unit,
            healthy: true,
            used: false,
            fire: self.fires,
            site: Vec::new(),
            pending: None,
            cap: None,
            force_true: false,
        }
    }

    /// Stops every further firing in this resolution, and logs it once.
    fn stop(&mut self) -> Flow {
        if !self.stopped && !self.dry {
            // What already happened stands; the Narrator, if any, decides what comes next.
            self.raise(events::CHAIN_STOPPED, Value::Unit, Visibility::TruthOnly)?;
        }
        self.stopped = true;
        Ok(())
    }

    /// Fires one copy of an ability with `event` bound. Returns whether it ran.
    pub(crate) fn fire_copy(&mut self, copy: &Copy, event: Value) -> Flow<bool> {
        self.fire_held(copy, event, false)
    }

    /// [`fire_copy`](Self::fire_copy), optionally for a holder that's dead.
    fn fire_held(&mut self, copy: &Copy, event: Value, even_if_dead: bool) -> Flow<bool> {
        let Some(ability) = self.rules.abilities.get(&copy.ability).cloned() else {
            return Err(LangError::UnknownAbility(copy.ability.clone()).into());
        };
        // A host may run a dead seat that doesn't know it's dead, but not one told of a hidden
        // death: that seat knows, and acts as the dead do.
        let told = copy
            .holder
            .seat()
            .is_some_and(|seat| store::hidden_death(&self.state, seat) == Some(Victim::Told));
        if let Some(seat) = copy.holder.seat()
            && store::acts_dead(&self.state, seat)
            && !ability.options.flags.dead_ok
            && (!even_if_dead || told)
        {
            return Ok(false);
        }
        if self.stopped(copy.holder) {
            return Ok(false);
        }
        let mut frame = self.frame(copy, &ability);
        frame.event = event;
        frame.healthy = self.copy_healthy(copy, None)?;
        let ability = self.effective(&ability, &frame)?;
        if let Some(guard) = &ability.guard
            && !self.test(&frame, None, guard)?
        {
            return Ok(false);
        }
        if !self.limit_allows(&frame, ability.options.limit.as_ref()) {
            return Ok(false);
        }
        if !self.spend()? {
            return Ok(false);
        }
        self.run_ability(&ability, frame)?;
        Ok(true)
    }

    /// Whether a player state stops this holder's abilities.
    pub(crate) fn stopped(&self, holder: Holder) -> bool {
        let seat = holder.seat();
        seat.is_some_and(|seat| store::stopped(self.rules, &self.state, seat))
    }

    /// Runs an ability's signature and body, then records how it resolved.
    pub(crate) fn run_ability(&mut self, ability: &Ability, mut frame: Frame) -> Flow {
        self.count_use(&frame, ability.options.limit.as_ref())?;
        let start = self.events.len();
        let snapshot = (!frame.healthy && !self.dry).then(|| (self.clone(), frame.clone()));
        let resolved = self.signature_and_body(ability, &mut frame)?;
        if self.dry {
            return Ok(());
        }
        let abnormal = match snapshot {
            None => false,
            Some((mut healthy, mut hframe)) => {
                healthy.dry = true;
                hframe.healthy = true;
                healthy.host.prompts = Prompts::Defaults;
                let hstart = healthy.events.len();
                // Any stop in the dry run counts as a different result.
                let ok = healthy.signature_and_body(ability, &mut hframe).is_ok();
                !ok || !same_outcome(
                    self.events.get(start..).unwrap_or(&[]),
                    healthy.events.get(hstart..).unwrap_or(&[]),
                )
            }
        };
        let mut data = BTreeMap::from([
            (store::F_ABILITY, Value::Name(ability.id.clone())),
            (store::F_HOLDER, store::seat_value(frame.holder.seat())),
            (crate::name!("healthy"), Value::Bool(frame.healthy)),
            (crate::name!("abnormal"), Value::Bool(abnormal)),
            (crate::name!("resolved"), Value::Bool(resolved)),
        ]);
        if let Trigger::Act {
            claim: Some(claim), ..
        } = &ability.trigger
        {
            data.insert(crate::name!("claim"), Value::Name(claim.clone()));
        }
        self.raise(
            events::ABILITY_RESOLVED,
            Value::Map(data),
            Visibility::TruthOnly,
        )
    }

    /// Chooses and declares the targets, lets intercepts rewrite them, then runs the body.
    /// Returns false if an intercept cancelled the action.
    fn signature_and_body(&mut self, ability: &Ability, frame: &mut Frame) -> Flow<bool> {
        if !ability.signature.targets.is_empty() {
            let mut targets = BTreeMap::new();
            for (i, pick) in ability.signature.targets.iter().enumerate() {
                if let Some(v) = frame.env.get(&pick.var) {
                    targets.insert(pick.var.clone(), v.clone());
                    continue;
                }
                frame.site = vec![u32::MAX, u32::try_from(i).unwrap_or(u32::MAX)];
                // Nobody is visited until nothing can stop the action or send it elsewhere.
                let unvisited = Pick {
                    visit: false,
                    ..pick.clone()
                };
                let value = self.pick(frame, &unvisited)?;
                frame.site.clear();
                targets.insert(pick.var.clone(), value);
            }
            let data = store::record([
                (store::F_ABILITY, Value::Name(ability.id.clone())),
                (store::F_ME, store::seat_value(frame.me)),
                (crate::name!("targets"), Value::Map(targets)),
            ]);
            let Some(data) = self.intercept(frame, &events::ACTION_DECLARED, data)? else {
                return Ok(false);
            };
            if let Some(Value::Map(t)) = data.get(&crate::name!("targets")) {
                frame.env.extend(t.clone());
            }
            for pick in ability.signature.targets.iter().filter(|pick| pick.visit) {
                if let Some(target) = frame.env.get(&pick.var).cloned() {
                    self.visits(frame, &target)?;
                }
            }
        }
        self.steps(frame, &ability.body)?;
        Ok(true)
    }

    pub(crate) fn holder_subject(holder: Holder) -> Subject {
        holder.seat().map_or(Subject::Game, Subject::Seat)
    }

    pub(crate) fn ability_vars(&self, frame: &Frame) -> BTreeMap<Name, Value> {
        let all = store::map(
            &self.state,
            Self::holder_subject(frame.holder),
            &store::ABILITY_VARS,
        );
        match all.get(&frame.ability) {
            Some(Value::Map(m)) => m.clone(),
            _ => BTreeMap::new(),
        }
    }

    pub(crate) fn set_ability_vars(&mut self, frame: &Frame, vars: BTreeMap<Name, Value>) -> Flow {
        let subject = Self::holder_subject(frame.holder);
        let mut all = store::map(&self.state, subject, &store::ABILITY_VARS);
        all.insert(frame.ability.clone(), Value::Map(vars));
        self.write(subject, &store::ABILITY_VARS, Value::Map(all))
    }

    /// Markers, variables and use counts that move with a role, read from a seat.
    pub(crate) fn role_state(&self, seat: SeatId) -> (Vec<Value>, Value, Value) {
        let markers = store::list(&self.state, Subject::Seat(seat), &store::MARKERS)
            .into_iter()
            .filter(|m| {
                store::field(m, &store::F_SCOPE).as_name().map(Name::as_str) == Some("role")
            })
            .collect();
        (
            markers,
            store::fact(&self.state, Subject::Seat(seat), &store::ROLE_VARS),
            store::fact(&self.state, Subject::Seat(seat), &store::ABILITY_VARS),
        )
    }

    /// Replaces the role-scoped state on a seat.
    pub(crate) fn put_role_state(
        &mut self,
        seat: SeatId,
        (markers, role_vars, ability_vars): (Vec<Value>, Value, Value),
    ) -> Flow {
        let subject = Subject::Seat(seat);
        let mut kept: Vec<Value> = store::list(&self.state, subject, &store::MARKERS)
            .into_iter()
            .filter(|m| {
                store::field(m, &store::F_SCOPE).as_name().map(Name::as_str) != Some("role")
            })
            .collect();
        kept.extend(markers);
        self.write(subject, &store::MARKERS, Value::List(kept))?;
        self.write(subject, &store::ROLE_VARS, role_vars)?;
        self.write(subject, &store::ABILITY_VARS, ability_vars)
    }

    pub(crate) fn scope_name(scope: StateScope) -> Value {
        Value::Name(match scope {
            StateScope::Player => crate::name!("player"),
            StateScope::Role => crate::name!("role"),
        })
    }
}

/// An event's trigger name and the data a filter sees.
pub(crate) fn event_name(event: &Event) -> Option<(Name, Value)> {
    match event {
        Event::Module { name, data, .. } => Some((name.clone(), data.clone())),
        Event::Told {
            seat, about, fact, ..
        } => Some((
            crate::name!("told"),
            store::record([
                (crate::name!("seat"), Value::Seat(*seat)),
                (crate::name!("about"), subject_value(*about)),
                (store::F_FACET, Value::Name(fact.0.clone())),
            ]),
        )),
        Event::Announced { about, fact, value } => Some((
            crate::name!("announced"),
            store::record([
                (crate::name!("about"), subject_value(*about)),
                (store::F_FACET, Value::Name(fact.0.clone())),
                (store::F_VALUE, value.clone()),
            ]),
        )),
        Event::PhaseEntered { phase, .. } => Some((
            crate::name!("phase-entered"),
            store::record([(store::F_PHASE, Value::Name(phase.0.clone()))]),
        )),
        _ => None,
    }
}

pub(crate) fn subject_value(subject: Subject) -> Value {
    match subject {
        Subject::Game => Value::Unit,
        Subject::Seat(s) => Value::Seat(s),
    }
}

/// Whether two runs had the same visible result: the same events, comparing what was shown
/// rather than who chose it.
fn same_outcome(a: &[Event], b: &[Event]) -> bool {
    fn key(e: &Event) -> Option<Event> {
        match e {
            Event::Told {
                seat,
                about,
                fact,
                look,
            } => Some(Event::Told {
                seat: *seat,
                about: *about,
                fact: fact.clone(),
                look: crate::layers::Look {
                    truth: Value::Unit,
                    shown: look.shown.clone(),
                    chosen_by: crate::layers::Chooser::Truth,
                },
            }),
            Event::Module { name, .. } if *name == events::ABILITY_RESOLVED => None,
            other => Some(other.clone()),
        }
    }
    a.iter().filter_map(key).eq(b.iter().filter_map(key))
}
