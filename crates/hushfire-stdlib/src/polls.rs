//! Polls: everyone answers a question that isn't about a player, and the count decides
//! ([ADR 0124](../../../docs/adr/0124-polls.md)).
//!
//! The pack writes the question and its answers, such as whether to go on or where to meet. When
//! the phase starts whoever is asked can answer, and can change their answer until everyone has
//! answered, time runs out or the Narrator closes it. Until then nobody else learns who has answered, or what.
//!
//! # Settings
//!
//! ```yaml
//! question: leave-the-road
//! answers: [yes, no]
//! passes: yes
//! ```
//!
//! - `question` (needed): its name. The pack words it as `question-leave-the-road`.
//! - `answers` (needed): from two to eight names, each worded as `answer-yes`.
//! - `passes`: one of the answers. The poll then passes if that answer wins, and fails otherwise.
//! - `needed`: `most` (the default) for the answer given most often, or `more-than-half` of
//!   everyone asked. On a tie no answer wins.
//! - `who`: `everyone` (the default), `leader`, or `team`, the last one
//!   [approved](crate::missions).
//! - `ballots`: `shown` (the default), or `secret` for only the counts.
//! - `seconds`: how long they have.
//!
//! # Commands
//!
//! | Action   | From           | Args                          |
//! | -------- | -------------- | ----------------------------- |
//! | `answer` | someone asked  | the answer's name             |
//! | `close`  | the Narrator   | unit: count what there is now |
//!
//! The Narrator can answer for someone with `answer` and `{seat, answer}`.
//!
//! # Events
//!
//! | Event            | Who sees it | Data                       |
//! | ---------------- | ----------- | -------------------------- |
//! | `poll-opened`    | everyone    | `{question, seats}`        |
//! | `poll-answered`  | the player  | `{seat, answer}`           |
//! | `poll-ballots`   | everyone    | `{ballots}`, unless secret |
//! | `answer-counted` | everyone    | `{answer, count}`, for each |
//! | `poll-decided`   | everyone    | `{question, answer}`       |
//! | `poll-undecided` | everyone    | `{question}`               |
//! | `poll-passed`    | everyone    | `{question}`               |
//! | `poll-failed`    | everyone    | `{question}`               |
//!
//! A poll ends in `poll-passed` or `poll-failed` if it has `passes`, and in `poll-decided` or
//! `poll-undecided` if it doesn't. A plan has an exit for both, and abilities hear them.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use hushfire_engine::event::Event;
use hushfire_engine::id::{DeadlineId, Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::store::WORKING;
use hushfire_engine::module::{EventDecl, Heard, Module, ModuleContext, Refusal, Unattended};
use hushfire_engine::name;
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{NarratorParts, of_module};
use hushfire_engine::screen::prompt::{Answer, Args, Choice, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use crate::abilities::{answer_correction, raise};
use crate::data::{end_timer, event, int, map, read_seats, seats, set_timer};
use crate::day::game_fact;
use crate::day::settings::{Fields, SECONDS, SettingsError, wrong};
use crate::missions::{CHOSEN_TEAM, LEADER, own, players};
use crate::records::narrator_only;

/// The module's identifier.
pub const POLLS: ModuleId = ModuleId(name!("polls"));

/// A question was asked. Public. Data: `{question, seats}`.
pub const POLL_OPENED: Name = name!("poll-opened");
/// Someone answered. Seen by that seat. Data: `{seat, answer}`.
pub const POLL_ANSWERED: Name = name!("poll-answered");
/// Who answered what. Public. Data: `{ballots}`.
pub const POLL_BALLOTS: Name = name!("poll-ballots");
/// How many gave an answer. Public. Data: `{answer, count}`.
pub const ANSWER_COUNTED: Name = name!("answer-counted");
/// An answer won. Public. Data: `{question, answer}`.
pub const POLL_DECIDED: Name = name!("poll-decided");
/// No answer won. Public. Data: `{question}`.
pub const POLL_UNDECIDED: Name = name!("poll-undecided");
/// The answer that passes won. Public. Data: `{question}`.
pub const POLL_PASSED: Name = name!("poll-passed");
/// The answer that passes didn't win. Public. Data: `{question}`.
pub const POLL_FAILED: Name = name!("poll-failed");

/// The events a pack's abilities hear.
pub const HEARD: [Name; 4] = [POLL_DECIDED, POLL_UNDECIDED, POLL_PASSED, POLL_FAILED];

/// The timer for answering.
pub const POLL_TIMER: DeadlineId = DeadlineId(name!("poll-timer"));

const QUESTION: Name = name!("question");
const ANSWERS: Name = name!("answers");
const ANSWER: Name = name!("answer");
const PASSES: Name = name!("passes");
const NEEDED: Name = name!("needed");
const WHO: Name = name!("who");
const BALLOTS: Name = name!("ballots");
const CLOSE: Name = name!("close");
const SEAT: Name = name!("seat");
const SEATS: Name = name!("seats");
const COUNT: Name = name!("count");

/// The most answers a question has.
const MOST_ANSWERS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Needed {
    Most,
    MoreThanHalf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Who {
    Everyone,
    Leader,
    Team,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ballots {
    Shown,
    Secret,
}

#[derive(Debug)]
struct Settings {
    question: Name,
    answers: Vec<Name>,
    passes: Option<Name>,
    needed: Needed,
    who: Who,
    ballots: Ballots,
    seconds: Option<u32>,
}

impl Settings {
    fn parse(settings: &Value) -> Result<Self, SettingsError> {
        let keys = [QUESTION, ANSWERS, PASSES, NEEDED, WHO, BALLOTS, SECONDS];
        let fields = Fields::new(settings, &keys)?;
        let question = fields
            .name(&QUESTION)?
            .ok_or(SettingsError::Missing(QUESTION))?;
        let answers = fields
            .get(&ANSWERS)
            .ok_or(SettingsError::Missing(ANSWERS))?;
        let answers: Option<Vec<Name>> = answers.as_list().and_then(|list| {
            let names = list.iter().map(|answer| answer.as_name().cloned());
            names.collect()
        });
        let answers = answers
            .filter(|list| (2..=MOST_ANSWERS).contains(&list.len()))
            .filter(|list| list.iter().collect::<BTreeSet<_>>().len() == list.len())
            .ok_or_else(|| wrong(&ANSWERS, "a list of 2 to 8 different names"))?;
        let passes = fields.name(&PASSES)?;
        if passes.as_ref().is_some_and(|p| !answers.contains(p)) {
            return Err(wrong(&PASSES, "one of the answers"));
        }
        let needed = [
            (name!("most"), Needed::Most),
            (name!("more-than-half"), Needed::MoreThanHalf),
        ];
        let who = [
            (name!("everyone"), Who::Everyone),
            (name!("leader"), Who::Leader),
            (name!("team"), Who::Team),
        ];
        let ballots = [
            (name!("shown"), Ballots::Shown),
            (name!("secret"), Ballots::Secret),
        ];
        Ok(Self {
            question,
            answers,
            passes,
            needed: fields.choice(&NEEDED, &needed, Needed::Most)?,
            who: fields.choice(&WHO, &who, Who::Everyone)?,
            ballots: fields.choice(&BALLOTS, &ballots, Ballots::Shown)?,
            seconds: fields.seconds()?,
        })
    }

    /// The events that end this poll: when the answer wanted wins, and when it doesn't.
    fn ends(&self) -> [Name; 2] {
        if self.passes.is_some() {
            [POLL_PASSED, POLL_FAILED]
        } else {
            [POLL_DECIDED, POLL_UNDECIDED]
        }
    }
}

/// A poll that hasn't ended, as far as whoever reads the events can tell.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Open {
    asked: Vec<SeatId>,
    answers: BTreeMap<SeatId, Name>,
}

impl Open {
    /// Reads the poll from the module's own events. `None` if there's none open.
    fn read<'e>(events: impl Iterator<Item = (&'e Name, &'e Value)>) -> Option<Self> {
        events.fold(None, |open, (name, data)| {
            if *name == POLL_OPENED {
                return Some(Self {
                    asked: read_seats(data.get(&SEATS)),
                    answers: BTreeMap::new(),
                });
            }
            let mut open: Self = open?;
            if HEARD.contains(name) {
                return None;
            }
            if *name == POLL_ANSWERED {
                let seat = data.get(&SEAT).and_then(Value::as_seat);
                let answer = data.get(&ANSWER).and_then(Value::as_name);
                open.answers.insert(seat?, answer?.clone());
            }
            Some(open)
        })
    }

    /// Whoever was asked and is still playing.
    fn answering(&self, playing: &[SeatId]) -> Vec<SeatId> {
        let asked = self.asked.iter().copied();
        asked.filter(|seat| playing.contains(seat)).collect()
    }

    fn all_answered(&self, playing: &[SeatId]) -> bool {
        let mut waited = self.answering(playing).into_iter();
        waited.all(|seat| self.answers.contains_key(&seat))
    }
}

fn public<const N: usize>(name: Name, data: [(Name, Value); N]) -> Event {
    event(POLLS, name, map(data), Visibility::Public)
}

/// Runs polls. See the [module docs](self).
#[derive(Debug, Clone, Default)]
pub struct Polls {
    rules: Option<Arc<Rules>>,
}

impl Polls {
    /// Polls whose outcomes a pack's abilities hear.
    #[must_use]
    pub fn with_rules(rules: Arc<Rules>) -> Self {
        Self { rules: Some(rules) }
    }

    /// Counts the answers of whoever is still playing, after `before`, and says what won.
    fn count(
        &self,
        ctx: &ModuleContext<'_>,
        settings: &Settings,
        open: &Open,
        mut before: Vec<Event>,
        rng: &mut DetRng,
    ) -> Vec<Event> {
        before.extend(end_timer(ctx.state, POLLS, POLL_TIMER));
        let asked = open.answering(&players(ctx.state));
        let given: Vec<(SeatId, &Name)> = asked
            .iter()
            .filter_map(|seat| Some((*seat, open.answers.get(seat)?)))
            .collect();
        if settings.ballots == Ballots::Shown && !given.is_empty() {
            let ballot = |(seat, answer): &(SeatId, &Name)| {
                map([
                    (SEAT, Value::Seat(*seat)),
                    (ANSWER, Value::Name((*answer).clone())),
                ])
            };
            let ballots = Value::List(given.iter().map(ballot).collect());
            before.push(public(POLL_BALLOTS, [(BALLOTS, ballots)]));
        }
        let how_many = |answer: &Name| given.iter().filter(|(_, a)| *a == answer).count();
        for answer in &settings.answers {
            let count = (COUNT, int(how_many(answer)));
            let answer = (ANSWER, Value::Name(answer.clone()));
            before.push(public(ANSWER_COUNTED, [answer, count]));
        }
        let most = settings.answers.iter().map(how_many).max().unwrap_or(0);
        let mut best = settings.answers.iter().filter(|a| how_many(a) == most);
        let enough = match settings.needed {
            Needed::Most => most > 0,
            Needed::MoreThanHalf => most.saturating_mul(2) > asked.len(),
        };
        let won = match (best.next(), best.next()) {
            (Some(answer), None) if enough => Some(answer),
            _ => None,
        };
        let question = (QUESTION, Value::Name(settings.question.clone()));
        let end = match (&settings.passes, won) {
            (Some(passes), Some(won)) if passes == won => public(POLL_PASSED, [question]),
            (Some(_), _) => public(POLL_FAILED, [question]),
            (None, Some(won)) => {
                let answer = (ANSWER, Value::Name(won.clone()));
                public(POLL_DECIDED, [question, answer])
            }
            (None, None) => public(POLL_UNDECIDED, [question]),
        };
        let heard = raise(self.rules.as_deref(), ctx, &before, vec![end], rng);
        before.extend(heard);
        before
    }
}

/// The open poll and its settings.
fn open(ctx: &ModuleContext<'_>) -> Option<(Open, Settings)> {
    let open = Open::read(own(ctx.history, &POLLS))?;
    Some((open, Settings::parse(ctx.settings).ok()?))
}

impl Module for Polls {
    fn id(&self) -> ModuleId {
        POLLS
    }

    fn events(&self) -> Vec<EventDecl> {
        let public = [
            POLL_OPENED,
            POLL_BALLOTS,
            ANSWER_COUNTED,
            POLL_DECIDED,
            POLL_UNDECIDED,
            POLL_PASSED,
            POLL_FAILED,
        ];
        let public = public.map(|name| EventDecl::new(name, VisibilityClass::Public));
        let private = EventDecl::new(POLL_ANSWERED, VisibilityClass::Seats);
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
            Ok(s) if s.seconds.is_some() => Unattended::Ends(s.ends().into()),
            _ => Unattended::Waits,
        }
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, rng: &mut DetRng) -> Vec<Event> {
        // Bad settings are caught when the pack is compiled.
        let Ok(settings) = Settings::parse(ctx.settings) else {
            return Vec::new();
        };
        let playing = players(ctx.state);
        let fact = |fact| game_fact(ctx.state, fact);
        let mut asked = match settings.who {
            Who::Everyone => playing.clone(),
            Who::Leader => fact(&LEADER).as_seat().into_iter().collect(),
            Who::Team => read_seats(Some(fact(&CHOSEN_TEAM))),
        };
        asked.retain(|seat| playing.contains(seat));
        let question = (QUESTION, Value::Name(settings.question.clone()));
        let opened = public(POLL_OPENED, [question, (SEATS, seats(&asked))]);
        if asked.is_empty() {
            let open = Open {
                asked,
                answers: BTreeMap::new(),
            };
            return self.count(ctx, &settings, &open, vec![opened], rng);
        }
        let timer = settings.seconds.map(|s| set_timer(POLLS, POLL_TIMER, s));
        std::iter::once(opened).chain(timer).collect()
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let (mut open, settings) = open(ctx).ok_or(Refusal(name!("not-now")))?;
        let playing = players(ctx.state);
        match command.action.as_str() {
            "close" => {
                narrator_only(command)?;
                Ok(self.count(ctx, &settings, &open, Vec::new(), rng))
            }
            "answer" => {
                let (seat, answer) = match command.actor {
                    Actor::Seat(seat) => (Some(seat), Some(&command.args)),
                    Actor::Facilitator => (
                        command.args.get(&SEAT).and_then(Value::as_seat),
                        command.args.get(&ANSWER),
                    ),
                    _ => (None, None),
                };
                let seat = seat
                    .filter(|seat| open.answering(&playing).contains(seat))
                    .ok_or(Refusal(name!("not-allowed")))?;
                let answer = answer
                    .and_then(Value::as_name)
                    .filter(|answer| settings.answers.contains(answer))
                    .ok_or(Refusal(name!("bad-answer")))?;
                let data = map([
                    (SEAT, Value::Seat(seat)),
                    (ANSWER, Value::Name(answer.clone())),
                ]);
                let answered = event(POLLS, POLL_ANSWERED, data, Visibility::seat(seat));
                open.answers.insert(seat, answer.clone());
                if open.all_answered(&playing) {
                    return Ok(self.count(ctx, &settings, &open, vec![answered], rng));
                }
                Ok(vec![answered])
            }
            _ => Err(Refusal(name!("unknown-action"))),
        }
    }

    /// Someone who died or left isn't waited for.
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
        match open(ctx) {
            Some((open, settings)) if open.all_answered(&players(ctx.state)) => {
                self.count(ctx, &settings, &open, Vec::new(), rng)
            }
            _ => Vec::new(),
        }
    }

    fn on_deadline(
        &self,
        ctx: &ModuleContext<'_>,
        deadline: &DeadlineId,
        rng: &mut DetRng,
    ) -> Vec<Event> {
        match open(ctx) {
            Some((open, settings)) if *deadline == POLL_TIMER => {
                self.count(ctx, &settings, &open, Vec::new(), rng)
            }
            _ => Vec::new(),
        }
    }

    fn prompts(&self, view: &SeatView, settings: &Value) -> Vec<Offer> {
        let open = Open::read(of_module(view.this_phase(), &POLLS));
        let (Some(open), Ok(settings)) = (open, Settings::parse(settings)) else {
            return Vec::new();
        };
        if !open.answering(&view.alive()).contains(&view.seat) {
            return Vec::new();
        }
        let choice = |answer: Name| Choice {
            wording: Text::new(format!("answer-{answer}")),
            id: answer,
        };
        let kind = PromptKind::ChooseOptions {
            choices: settings.answers.into_iter().map(choice).collect(),
            least: 1,
            most: 1,
        };
        let id = format!("poll-{}", view.phases_entered());
        let wording = Text::new(format!("question-{}", settings.question));
        let mut prompt = Prompt::asked(id, name!("poll-question"), kind, wording);
        prompt.can_change = true;
        let given = open.answers.get(&view.seat).cloned();
        prompt.current = given.map(|answer| Answer::Options(vec![answer]));
        prompt.deadline = settings.seconds.map(|_| POLL_TIMER);
        vec![Offer {
            prompt,
            reply: Reply::new(ANSWER, Args::Answer).for_seat(SEAT, Some(ANSWER)),
        }]
    }

    fn narrator(&self, _: &GameState, view: &PublicView, _: &Value) -> NarratorParts {
        let open = Open::read(of_module(view.this_phase(), &POLLS));
        let close = open.map(|_| {
            let id = format!("poll-close-{}", view.phases_entered());
            let (label, kind) = (name!("poll-close"), PromptKind::Acknowledge);
            Offer {
                prompt: Prompt::offered(id, label, kind, Text::new("poll-close")),
                reply: Reply::new(CLOSE, Args::Fixed(Value::Unit)),
            }
        });
        NarratorParts {
            offers: close.into_iter().collect(),
            ..NarratorParts::default()
        }
    }

    fn working_facts(&self) -> Vec<Fact> {
        WORKING.into_iter().map(Fact).collect()
    }
}
