//! Trials: a player defends themselves, and then everyone else judges them
//! ([ADR 0121](../../../../docs/adr/0121-trials.md)).
//!
//! It follows a [vote](super::vote) whose `outcome` is `announce`. Whoever it chose is on trial:
//!
//! 1. **The defence.** They have the table's attention until they say they've finished, the Narrator
//!    ends it, or time runs out.
//! 2. **The judgement.** Everyone else who's playing says guilty, innocent or abstains, and can change
//!    their mind until it's counted.
//!
//! More saying guilty than innocent convicts them. The phase ends with [`CONVICTED`], [`ACQUITTED`]
//! or [`TRIAL_DROPPED`], when there's nobody left to try, and a plan needs an exit on each. After an
//! acquittal a plan can go back to the vote.
//!
//! **Nobody is told who has judged, or how, until it's counted.** Then everyone sees each verdict,
//! or only how many there were of each with `ballots: secret`.
//!
//! Who's playing is whoever is shown alive ([ADR 0040]).
//!
//! # Settings
//!
//! - `defence`: how many seconds the defence has.
//! - `seconds`: how many the judgement has. Whoever hasn't said by then abstains.
//! - `ballots`: `shown` (the default) or `secret`.
//! - `outcome`: `execute` (the default) puts a convicted player to death as an execution, which
//!   abilities can stop or react to. `announce` only says so.
//! - `reveal`: the fact everyone is told about someone executed, such as `role`.
//!
//! # Commands
//!
//! | Action  | From            | Args                                 |
//! | ------- | --------------- | ------------------------------------ |
//! | `rest`  | the accused     | unit: they've finished               |
//! | `judge` | everyone judging | `guilty`, `innocent` or `abstain`   |
//! | `close` | the Narrator    | unit: end the defence, or count      |
//!
//! The Narrator can send `rest` for the accused, and sends `judge` with `{seat, verdict}`.
//!
//! # Events
//!
//! | Event           | Who sees it | Data                                         |
//! | --------------- | ----------- | -------------------------------------------- |
//! | `trial-opened`  | everyone    | `{seat}`                                     |
//! | `judging-opened` | everyone   | `{seat, seats}`                              |
//! | `judged`        | the player  | `{seat, verdict}`                            |
//! | `trial-counted` | everyone    | `{seat, guilty, innocent, abstain, ballots}` |
//! | `convicted`     | everyone    | `{seat}`                                     |
//! | `acquitted`     | everyone    | `{seat}`                                     |
//! | `trial-dropped` | everyone    | nothing                                      |
//!
//! With a pack's rules ([`Trial::with_rules`]), abilities hear [`HEARD`].
//!
//! [ADR 0040]: ../../../../docs/adr/0040-shown-alive-and-hidden-deaths.md

use std::collections::BTreeMap;
use std::sync::Arc;

use hushfire_engine::event::Event;
use hushfire_engine::id::{DeadlineId, Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command};
use hushfire_engine::language::events::EXECUTION;
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::store::WORKING;
use hushfire_engine::module::{EventDecl, Heard, Module, ModuleContext, Refusal, Unattended};
use hushfire_engine::name;
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{NarratorParts, TableParts, of_module, story};
use hushfire_engine::screen::prompt::{Answer, Args, Choice, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use super::settings::{Fields, SECONDS, SettingsError};
use super::vote::{CHOSEN, VOTE};
use crate::abilities::{answer_correction, put_out, raise};
use crate::data::{end_timer, event, int, map, read_seats, seats, set_timer};
use crate::missions::{own, players};
use crate::records::narrator_only;

/// The module's identifier.
pub const TRIAL: ModuleId = ModuleId(name!("trial"));

/// Someone is on trial, and defends themselves. Public. Data: `{seat}`.
pub const TRIAL_OPENED: Name = name!("trial-opened");
/// These seats judge them. Public. Data: `{seat, seats}`.
pub const JUDGING_OPENED: Name = name!("judging-opened");
/// Someone said what they think. Seen by that seat. Data: `{seat, verdict}`.
pub const JUDGED: Name = name!("judged");
/// How it came out. Public. Data: `{seat, guilty, innocent, abstain, ballots}`, without the ballots
/// if they're secret.
pub const TRIAL_COUNTED: Name = name!("trial-counted");
/// They were found guilty. Public. Data: `{seat}`.
pub const CONVICTED: Name = name!("convicted");
/// They weren't. Public. Data: `{seat}`.
pub const ACQUITTED: Name = name!("acquitted");
/// There's nobody to try, or whoever was on trial died or left. Public.
pub const TRIAL_DROPPED: Name = name!("trial-dropped");

/// The events a pack's abilities hear.
pub const HEARD: [Name; 4] = [TRIAL_OPENED, TRIAL_COUNTED, CONVICTED, ACQUITTED];

/// The timer for the defence, and then for the judgement.
pub const TRIAL_TIMER: DeadlineId = DeadlineId(name!("trial-timer"));

const REST: Name = name!("rest");
const JUDGE: Name = name!("judge");
const CLOSE: Name = name!("close");
const GUILTY: Name = name!("guilty");
const INNOCENT: Name = name!("innocent");
const ABSTAIN: Name = name!("abstain");
const VERDICTS: [Name; 3] = [GUILTY, INNOCENT, ABSTAIN];
const VERDICT: Name = name!("verdict");
const SEAT: Name = name!("seat");
const SEATS: Name = name!("seats");
const BALLOTS: Name = name!("ballots");
const DEFENCE: Name = name!("defence");
const OUTCOME: Name = name!("outcome");
const REVEAL: Name = name!("reveal");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ballots {
    Shown,
    Secret,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Execute,
    Announce,
}

#[derive(Debug)]
struct Settings {
    defence: Option<u32>,
    seconds: Option<u32>,
    ballots: Ballots,
    outcome: Outcome,
    reveal: Option<Fact>,
}

impl Settings {
    fn parse(settings: &Value) -> Result<Self, SettingsError> {
        let fields = Fields::new(settings, &[DEFENCE, SECONDS, BALLOTS, OUTCOME, REVEAL])?;
        let ballots = [
            (name!("shown"), Ballots::Shown),
            (name!("secret"), Ballots::Secret),
        ];
        let outcomes = [
            (name!("execute"), Outcome::Execute),
            (name!("announce"), Outcome::Announce),
        ];
        let outcome = fields.choice(&OUTCOME, &outcomes, Outcome::Execute)?;
        let reveal = fields.name(&REVEAL)?.map(Fact);
        if reveal.is_some() && outcome == Outcome::Announce {
            return Err(super::settings::wrong(
                &REVEAL,
                "left out when nobody is executed",
            ));
        }
        Ok(Self {
            defence: fields.int(&DEFENCE, 1, 3600)?,
            seconds: fields.seconds()?,
            ballots: fields.choice(&BALLOTS, &ballots, Ballots::Shown)?,
            outcome,
            reveal,
        })
    }
}

/// A trial that hasn't ended, as far as whoever reads the events can tell.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Open {
    accused: SeatId,
    /// Who judges, once the defence is over.
    judges: Option<Vec<SeatId>>,
    verdicts: BTreeMap<SeatId, Name>,
}

impl Open {
    /// Reads the trial from the module's own events. `None` if there's none open.
    fn read<'e>(events: impl Iterator<Item = (&'e Name, &'e Value)>) -> Option<Self> {
        events.fold(None, |open, (name, data)| {
            let seat = data.get(&SEAT).and_then(Value::as_seat);
            if *name == TRIAL_OPENED {
                return Some(Self {
                    accused: seat?,
                    judges: None,
                    verdicts: BTreeMap::new(),
                });
            }
            let mut open: Self = open?;
            match name.as_str() {
                "judging-opened" => open.judges = Some(read_seats(data.get(&SEATS))),
                "judged" => {
                    let verdict = data.get(&VERDICT).and_then(Value::as_name);
                    open.verdicts.insert(seat?, verdict?.clone());
                }
                "trial-counted" | "convicted" | "acquitted" | "trial-dropped" => return None,
                _ => {}
            }
            Some(open)
        })
    }

    /// Whoever judges and is still playing.
    fn judging(&self, playing: &[SeatId]) -> Vec<SeatId> {
        let judges = self.judges.iter().flatten().copied();
        judges.filter(|seat| playing.contains(seat)).collect()
    }
}

/// Runs trials. See the [module docs](self).
#[derive(Debug, Clone, Default)]
pub struct Trial {
    rules: Option<Arc<Rules>>,
}

/// One input's events as they're made.
struct Run<'a> {
    ctx: &'a ModuleContext<'a>,
    rules: Option<&'a Rules>,
    settings: Settings,
    events: Vec<Event>,
}

impl Run<'_> {
    fn publish(&mut self, name: Name, data: Value) {
        let event = event(TRIAL, name, data, Visibility::Public);
        self.events.push(event);
    }

    /// Publishes an event that abilities hear.
    fn raise(&mut self, name: Name, data: Value, rng: &mut DetRng) {
        let raised = vec![event(TRIAL, name, data, Visibility::Public)];
        let heard = raise(self.rules, self.ctx, &self.events, raised, rng);
        self.events.extend(heard);
    }

    fn time(&mut self, seconds: Option<u32>) {
        let end = end_timer(self.ctx.state, TRIAL, TRIAL_TIMER);
        let timer = seconds.map(|s| set_timer(TRIAL, TRIAL_TIMER, s));
        // Setting a timer replaces the one before it.
        self.events.extend(timer.or(end));
    }

    /// Starts the trial of whoever the last vote chose.
    fn start(&mut self, rng: &mut DetRng) {
        // A choice that's been tried already isn't tried again.
        let since =
            self.ctx.history.iter().rev().take_while(
                |event| !matches!(event, Event::Module { module, .. } if *module == TRIAL),
            );
        let chosen = since.into_iter().find_map(|event| match event {
            Event::Module {
                module, name, data, ..
            } if *module == VOTE && *name == CHOSEN => data.get(&SEAT)?.as_seat(),
            _ => None,
        });
        let playing = players(self.ctx.state);
        let Some(accused) = chosen.filter(|seat| playing.contains(seat)) else {
            return self.publish(TRIAL_DROPPED, Value::Unit);
        };
        let data = map([(SEAT, Value::Seat(accused))]);
        self.raise(TRIAL_OPENED, data, rng);
        self.time(self.settings.defence);
    }

    /// The defence is over, and everyone else judges.
    fn open_judging(&mut self, open: &Open, rng: &mut DetRng) {
        let mut judges = players(self.ctx.state);
        judges.retain(|seat| *seat != open.accused);
        if judges.is_empty() {
            return self.count(open, rng);
        }
        let accused = (SEAT, Value::Seat(open.accused));
        self.publish(JUDGING_OPENED, map([accused, (SEATS, seats(&judges))]));
        self.time(self.settings.seconds);
    }

    /// Counts the verdicts of whoever is still playing. Whoever hasn't given one abstains.
    fn count(&mut self, open: &Open, rng: &mut DetRng) {
        self.time(None);
        let judges = open.judging(&players(self.ctx.state));
        let given = |seat: &SeatId| open.verdicts.get(seat).cloned().unwrap_or(ABSTAIN);
        let how_many = |verdict: &Name| judges.iter().filter(|s| given(s) == *verdict).count();
        let accused = (SEAT, Value::Seat(open.accused));
        let mut data = vec![accused.clone()];
        data.extend(VERDICTS.map(|verdict| (verdict.clone(), int(how_many(&verdict)))));
        if self.settings.ballots == Ballots::Shown {
            let ballot = |seat: &SeatId| {
                map([
                    (SEAT, Value::Seat(*seat)),
                    (VERDICT, Value::Name(given(seat))),
                ])
            };
            data.push((BALLOTS, Value::List(judges.iter().map(ballot).collect())));
        }
        let guilty = how_many(&GUILTY) > how_many(&INNOCENT);
        self.raise(TRIAL_COUNTED, map(data), rng);
        let name = if guilty { CONVICTED } else { ACQUITTED };
        self.raise(name, map([accused]), rng);
        if guilty && self.settings.outcome == Outcome::Execute {
            let reveal = self.settings.reveal.as_ref();
            let how = (EXECUTION, reveal);
            let death = put_out(self.rules, self.ctx, &self.events, open.accused, how, rng);
            self.events.extend(death);
        }
    }

    /// Goes on without whoever hasn't finished or answered.
    fn go_on(&mut self, open: &Open, rng: &mut DetRng) {
        if open.judges.is_none() {
            self.open_judging(open, rng);
        } else {
            self.count(open, rng);
        }
    }
}

impl Trial {
    /// Trials whose outcomes a pack's abilities hear.
    #[must_use]
    pub fn with_rules(rules: Arc<Rules>) -> Self {
        Self { rules: Some(rules) }
    }

    fn run<'a>(&'a self, ctx: &'a ModuleContext<'a>) -> Option<Run<'a>> {
        Some(Run {
            ctx,
            rules: self.rules.as_deref(),
            // Bad settings are caught when the pack is compiled.
            settings: Settings::parse(ctx.settings).ok()?,
            events: Vec::new(),
        })
    }
}

fn open(ctx: &ModuleContext<'_>) -> Option<Open> {
    Open::read(own(ctx.history, &TRIAL))
}

impl Module for Trial {
    fn id(&self) -> ModuleId {
        TRIAL
    }

    fn events(&self) -> Vec<EventDecl> {
        let public = [
            TRIAL_OPENED,
            JUDGING_OPENED,
            TRIAL_COUNTED,
            CONVICTED,
            ACQUITTED,
            TRIAL_DROPPED,
        ];
        let public = public.map(|name| EventDecl::new(name, VisibilityClass::Public));
        let private = EventDecl::new(JUDGED, VisibilityClass::Seats);
        public.into_iter().chain([private]).collect()
    }

    fn abilities(&self) -> Option<&Rules> {
        self.rules.as_deref()
    }

    fn check_settings(&self, _: &PhaseId, settings: &Value) -> Result<(), String> {
        let parsed = Settings::parse(settings);
        parsed.map(|_| ()).map_err(|e| e.to_string())
    }

    fn waits_for_answers(&self) -> bool {
        true
    }

    fn unattended(&self, settings: &Value) -> Unattended {
        match Settings::parse(settings) {
            Ok(s) if s.seconds.is_some() && s.defence.is_some() => {
                Unattended::Ends(vec![CONVICTED, ACQUITTED, TRIAL_DROPPED])
            }
            _ => Unattended::Waits,
        }
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, rng: &mut DetRng) -> Vec<Event> {
        self.run(ctx).map_or_default(|mut run| {
            run.start(rng);
            run.events
        })
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let not_now = || Refusal(name!("not-now"));
        let not_allowed = || Refusal(name!("not-allowed"));
        let mut open = open(ctx).ok_or_else(not_now)?;
        let mut run = self.run(ctx).ok_or_else(not_now)?;
        match command.action.as_str() {
            "close" => {
                narrator_only(command)?;
                run.go_on(&open, rng);
            }
            "rest" => {
                let by = [Actor::Seat(open.accused), Actor::Facilitator];
                if !by.contains(&command.actor) {
                    return Err(not_allowed());
                }
                if open.judges.is_some() {
                    return Err(not_now());
                }
                run.open_judging(&open, rng);
            }
            "judge" => {
                let (seat, verdict) = match command.actor {
                    Actor::Seat(seat) => (Some(seat), Some(&command.args)),
                    Actor::Facilitator => (
                        command.args.get(&SEAT).and_then(Value::as_seat),
                        command.args.get(&VERDICT),
                    ),
                    _ => (None, None),
                };
                if open.judges.is_none() {
                    return Err(not_now());
                }
                let judging = open.judging(&players(ctx.state));
                let seat = seat
                    .filter(|seat| judging.contains(seat))
                    .ok_or_else(not_allowed)?;
                let verdict = verdict
                    .and_then(Value::as_name)
                    .filter(|verdict| VERDICTS.contains(verdict))
                    .ok_or(Refusal(name!("bad-answer")))?;
                let data = map([
                    (SEAT, Value::Seat(seat)),
                    (VERDICT, Value::Name(verdict.clone())),
                ]);
                let judged = event(TRIAL, JUDGED, data, Visibility::seat(seat));
                run.events.push(judged);
                open.verdicts.insert(seat, verdict.clone());
                if judging.iter().all(|s| open.verdicts.contains_key(s)) {
                    run.count(&open, rng);
                }
            }
            _ => return Err(Refusal(name!("unknown-action"))),
        }
        Ok(run.events)
    }

    /// Someone who died or left isn't waited for, or tried.
    fn on_heard(
        &self,
        ctx: &ModuleContext<'_>,
        from: &Heard,
        events: &[Event],
        rng: &mut DetRng,
    ) -> Vec<Event> {
        let told = answer_correction(self.rules.as_deref(), ctx, from, events, rng);
        if !told.is_empty() {
            // What the abilities did is heard next.
            return told;
        }
        let (Some(open), Some(mut run)) = (open(ctx), self.run(ctx)) else {
            return Vec::new();
        };
        let playing = players(ctx.state);
        let judging = open.judging(&playing);
        if !playing.contains(&open.accused) {
            run.time(None);
            run.publish(TRIAL_DROPPED, Value::Unit);
        } else if open.judges.is_some() && judging.iter().all(|s| open.verdicts.contains_key(s)) {
            run.count(&open, rng);
        }
        run.events
    }

    fn on_deadline(
        &self,
        ctx: &ModuleContext<'_>,
        deadline: &DeadlineId,
        rng: &mut DetRng,
    ) -> Vec<Event> {
        match (open(ctx), self.run(ctx)) {
            (Some(open), Some(mut run)) if *deadline == TRIAL_TIMER => {
                run.go_on(&open, rng);
                run.events
            }
            _ => Vec::new(),
        }
    }

    fn table(&self, view: &PublicView, _: &Value) -> TableParts {
        let open = Open::read(of_module(view.this_phase(), &TRIAL));
        let accused = open.map(|open| (open.accused, Text::new("on-trial")));
        TableParts {
            badges: accused.into_iter().collect(),
            ..TableParts::default()
        }
    }

    fn prompts(&self, view: &SeatView, settings: &Value) -> Vec<Offer> {
        let open = Open::read(of_module(view.this_phase(), &TRIAL));
        let (Some(open), Ok(settings)) = (open, Settings::parse(settings)) else {
            return Vec::new();
        };
        let id = |what: &str| format!("{what}-{}", view.phases_entered());
        if open.judges.is_none() {
            if view.seat != open.accused {
                return Vec::new();
            }
            let (label, kind) = (name!("rest-defence"), PromptKind::Acknowledge);
            let mut prompt = Prompt::asked(id("defence"), label, kind, Text::new("rest-defence"));
            prompt.deadline = settings.defence.map(|_| TRIAL_TIMER);
            let reply = Reply::new(REST, Args::Fixed(Value::Unit));
            return vec![Offer { prompt, reply }];
        }
        if !open.judging(&view.alive()).contains(&view.seat) {
            return Vec::new();
        }
        let choice = |verdict: Name| Choice {
            wording: Text::new(format!("judge-{verdict}")),
            id: verdict,
        };
        let kind = PromptKind::ChooseOptions {
            choices: VERDICTS.map(choice).into(),
            least: 1,
            most: 1,
        };
        let wording = Text::new("judge-accused").with(SEAT, &Value::Seat(open.accused));
        let mut prompt = Prompt::asked(id("judge"), name!("judge-accused"), kind, wording);
        prompt.can_change = true;
        let given = open.verdicts.get(&view.seat).cloned();
        prompt.current = given.map(|verdict| Answer::Options(vec![verdict]));
        prompt.deadline = settings.seconds.map(|_| TRIAL_TIMER);
        vec![Offer {
            prompt,
            reply: Reply::new(JUDGE, Args::Answer).for_seat(SEAT, Some(VERDICT)),
        }]
    }

    fn narrator(&self, _: &GameState, view: &PublicView, _: &Value) -> NarratorParts {
        let open = Open::read(of_module(view.this_phase(), &TRIAL));
        let close = open.map(|open| {
            let key = if open.judges.is_none() {
                "defence-close"
            } else {
                "judging-close"
            };
            let id = format!("{key}-{}", view.phases_entered());
            let kind = PromptKind::Acknowledge;
            Offer {
                prompt: Prompt::offered(id, name!("trial-close"), kind, Text::new(key)),
                reply: Reply::new(CLOSE, Args::Fixed(Value::Unit)),
            }
        });
        NarratorParts {
            offers: close.into_iter().collect(),
            ..NarratorParts::default()
        }
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        let mut text = story(name, data);
        if *name == TRIAL_COUNTED && data.get(&BALLOTS).is_none_or(|b| b.as_list() == Some(&[])) {
            text.key.push_str("-secret");
        }
        Some(text)
    }

    fn working_facts(&self) -> Vec<Fact> {
        WORKING.into_iter().map(Fact).collect()
    }
}
