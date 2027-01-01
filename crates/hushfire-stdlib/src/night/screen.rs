//! How the night looks on screens.
//!
//! A padded wake gets a prompt of the same kind, with the same choices, as a real one, so every
//! phone at the table looks alike. Only the wording tells its player that nothing will happen.

use std::collections::BTreeMap;

use hushfire_engine::event::{Event, PlayerEvent};
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::language::ast::Note;
use hushfire_engine::language::run::Earlier;
use hushfire_engine::layers::{Look, Subject};
use hushfire_engine::name;
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::screen::describe::{self, NarratorParts, TableParts, of_module};
use hushfire_engine::screen::prompt::{
    Answer, Args, Choice as Option_, Offer, Prompt, PromptKind, Reply, Together,
};
use hushfire_engine::screen::text::{Detail, Text};
use hushfire_engine::screen::view::{
    Awake, Checklist, ChecklistSlot, Night, SlotState, Told, Waiting,
};
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;

use crate::abilities::announce_life;
use crate::data::read_seats;
use crate::day::is_alive;

use super::order::{ID, PREPARED_ANSWER, offers_seats, option_id};
use super::record::{Choice, Held, News, Prepared, Question, Record, Until, kind_name};
use super::schedule::Slot;
use super::settings::NightSettings;
use super::{
    ALIVE, ANSWER, CHOICE_MADE, CHOOSE, CLOSE_SLOT, DAWN, DECIDE, HOLD_DEATHS, MODULE,
    NIGHT_ANSWERED, NIGHT_ASK_WITHDRAWN, NIGHT_ASKED, NIGHT_CHANGED, NIGHT_SET, PACE_CHANGED,
    PREPARE, SLOT_OPENED, WOKEN,
};

const ROLE: Name = name!("role");
const WITH: Name = name!("with");
const SEATS: Name = name!("seats");
const TARGET: Name = name!("target");
const BY: Name = name!("by");
const ASK: Name = name!("ask");
const TURN: Name = name!("turn");

/// The public table's night, while a slot is open.
pub(super) fn table(view: &PublicView) -> TableParts {
    TableParts {
        night: open_slot(view.this_phase()).map(|(slot, _)| slot),
        ..TableParts::default()
    }
}

/// The open slot and the module's events since it opened, as the viewer saw them.
fn open_slot(events: &[PlayerEvent]) -> Option<(Night, Vec<(&Name, &Value)>)> {
    let events: Vec<(&Name, &Value)> = of_module(events, &MODULE).collect();
    let at = events.iter().rposition(|(name, _)| **name == SLOT_OPENED)?;
    let since = events.get(at..)?;
    if since.iter().any(|(name, _)| **name == DAWN) {
        return None;
    }
    let (_, data) = since.first()?;
    let number = |key: Name| {
        data.get(&key)
            .and_then(Value::as_int)
            .and_then(|n| u32::try_from(n).ok())
    };
    let night = Night {
        number: number(name!("night"))?,
        slot: number(name!("slot"))?.saturating_add(1),
        slots: since
            .iter()
            .rev()
            .find(|(name, _)| **name == NIGHT_CHANGED)
            .and_then(|(_, data)| data.get(&name!("slots"))?.as_int())
            .and_then(|n| u32::try_from(n).ok())
            .or_else(|| number(name!("slots")))?,
        roles: data
            .get(&name!("roles"))
            .and_then(Value::as_list)
            .unwrap_or_default()
            .iter()
            .filter_map(|r| r.as_name().cloned())
            .collect(),
        planning: data
            .get(&name!("planning"))
            .and_then(Value::as_bool)
            .unwrap_or(false),
    };
    Some((night, since.to_vec()))
}

/// What an ability asks this seat in the open slot, if it hasn't answered yet, then a woken
/// seat's choices: one for each of its turns.
pub(super) fn prompts(view: &SeatView) -> Vec<Offer> {
    let Some((night, events)) = open_slot(view.this_phase()) else {
        return Vec::new();
    };
    let turn_of = |data: &Value| {
        data.get(&TURN)
            .and_then(Value::as_int)
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or(0)
    };
    let asked = events
        .iter()
        .rposition(|(name, _)| **name == NIGHT_ASKED)
        .filter(|at| {
            let since = events.iter().skip(at.saturating_add(1));
            !since
                .map(|(name, _)| *name)
                .any(|name| *name == NIGHT_ANSWERED || *name == NIGHT_ASK_WITHDRAWN)
        })
        .and_then(|at| events.get(at))
        .map(|(_, data)| answer_offer(view, &night, data));
    let wakes = events.iter().filter(|(name, _)| **name == WOKEN);
    asked
        .into_iter()
        .chain(wakes.map(|(_, woken)| {
            let turn = turn_of(woken);
            let chosen = events
                .iter()
                .rev()
                .find(|(name, data)| **name == CHOICE_MADE && turn_of(data) == turn);
            offer(view, &night, woken, turn, chosen.map(|(_, data)| *data))
        }))
        .collect()
}

/// The prompt for what an ability asks this seat at night (ADR 0039).
fn answer_offer(view: &SeatView, night: &Night, data: &Value) -> Offer {
    let get = |key: &Name| data.get(key).unwrap_or(&Value::Unit);
    let ask = get(&ASK);
    let optional = ask.get(&name!("optional")).and_then(Value::as_bool) == Some(true);
    let (mut kind, _) = asked(Some(ask), view.alive());
    if optional
        && let PromptKind::ChooseSeats { least, .. } | PromptKind::ChooseOptions { least, .. } =
            &mut kind
    {
        *least = 0;
    }
    let ability = get(&name!("ability"));
    let wording = Text::new(format!(
        "night-answer-{}",
        ability.as_name().map_or("", Name::as_str)
    ))
    .or("night-answer")
    .with(name!("ability"), ability)
    .with(BY, get(&BY));
    let key = format!("night-answer-{}-{}", night.number, night.slot);
    let mut prompt = Prompt::asked(key, NIGHT_ASKED, kind, wording);
    let mut reply = Reply::new(ANSWER, Args::Answer);
    if optional {
        prompt.pass = Some(Text::new("night-pass"));
        reply = reply.passing(ANSWER, Value::Unit);
    }
    Offer { prompt, reply }
}

/// The prompt for one turn, with what was last chosen for it.
fn offer(
    view: &SeatView,
    night: &Night,
    woken: &Value,
    turn: usize,
    chosen: Option<&Value>,
) -> Offer {
    let (kind, options) = asked(woken.get(&ASK), view.alive());
    let general = if options.is_empty() {
        "night-choice"
    } else {
        "night-options"
    };
    let n = match &kind {
        PromptKind::ChooseSeats { most, .. } | PromptKind::ChooseOptions { most, .. } => *most,
        PromptKind::YesNo | PromptKind::Acknowledge | PromptKind::Write { .. } => 1,
    };
    let wording = match woken.get(&ROLE).and_then(Value::as_name) {
        Some(role) => Text::new(format!("night-choice-{role}"))
            .or(general)
            .with(ROLE, &Value::Name(role.clone()))
            .with(name!("n"), &Value::Int(i64::from(n))),
        None => Text::new("night-decoy"),
    };
    let group: Vec<SeatId> = read_seats(woken.get(&WITH));
    let key = match turn {
        0 => format!("night-{}-{}", night.number, night.slot),
        turn => format!("night-{}-{}-{turn}", night.number, night.slot),
    };
    let mut prompt = Prompt::asked(key, name!("night-choice"), kind, wording);
    // A pack can word passing for its role, such as "Not tonight".
    prompt.pass = Some(match woken.get(&ROLE).and_then(Value::as_name) {
        Some(role) => Text::new(format!("night-pass-{role}")).or("night-pass"),
        None => Text::new("night-pass"),
    });
    prompt.can_change = true;
    prompt.current = chosen
        .and_then(|data| data.get(&TARGET))
        .and_then(|target| answer(target, &options));
    if group.len() > 1 {
        prompt.together = Some(Together {
            seats: group,
            by: chosen
                .and_then(|data| data.get(&BY))
                .and_then(Value::as_seat),
        });
    }
    // A later turn says which it is; the first is a bare answer, as it always was.
    let (args, pass) = match turn {
        0 => (Args::Answer, Value::Unit),
        turn => {
            let which = std::collections::BTreeMap::from([(TURN, crate::data::int(turn))]);
            let mut pass = which.clone();
            pass.insert(TARGET, Value::Unit);
            (Args::Under(TARGET, which), Value::Map(pass))
        }
    };
    Offer {
        prompt,
        reply: Reply::new(CHOOSE, args)
            .passing(CHOOSE, pass)
            .for_seat(name!("seat"), Some(TARGET)),
    }
}

/// The checklist, the results waiting for a release point, and closing the slot.
pub(super) fn narrator(
    state: &GameState,
    record: &Record,
    settings: &NightSettings,
) -> NarratorParts {
    let Some(open) = record.slot else {
        return NarratorParts::default();
    };
    let role_of = |step: usize| settings.steps.get(step).map(|s| s.role.clone());
    let slots = record
        .slots
        .iter()
        .enumerate()
        .map(|(index, slot)| ChecklistSlot {
            roles: match slot {
                Slot::Planning => Vec::new(),
                Slot::Steps(steps) => steps.iter().filter_map(|s| role_of(*s)).collect(),
            },
            planning: *slot == Slot::Planning,
            state: match index.cmp(&open) {
                std::cmp::Ordering::Less => SlotState::Done,
                std::cmp::Ordering::Equal => SlotState::Open,
                std::cmp::Ordering::Greater => SlotState::ToCome,
            },
        })
        .collect();
    let awake = record
        .woken
        .iter()
        .enumerate()
        .map(|(at, wake)| Awake {
            seat: wake.seat,
            role: wake.source().and_then(role_of),
            chose: wake
                .step
                .and_then(|_| choice_for(record, at))
                .and_then(|target| answer(target, &[])),
        })
        .collect();
    let planning = record.slots.get(open) == Some(&Slot::Planning);
    let last = open.saturating_add(1) >= record.slots.len();
    let wording = if record.ready {
        "end-night-now"
    } else if planning {
        "begin-waking"
    } else if last {
        "end-night"
    } else {
        "close-slot"
    };
    let dying = Value::List(record.dying.iter().copied().map(Value::Seat).collect());
    let closing = if record.ready && !record.dying.is_empty() {
        Text::new("end-night-deaths").with(SEATS, &dying)
    } else {
        Text::new(wording)
    };
    let offer = match &record.asking {
        Some((_, question)) => decision(record, open, question),
        None => Offer {
            prompt: Prompt::offered(
                // Its own prompt, so that pressing twice to end the night doesn't cut it short.
                format!(
                    "{}-{}-{}",
                    if record.ready {
                        "end-now"
                    } else {
                        "close-slot"
                    },
                    record.night,
                    open.saturating_add(1)
                ),
                CLOSE_SLOT,
                PromptKind::Acknowledge,
                closing,
            ),
            reply: Reply::new(CLOSE_SLOT, Args::Fixed(crate::data::int(open))),
        },
    };
    let mut offers: Vec<Offer> = record
        .prepared
        .iter()
        .filter(|_| planning)
        .map(|p| preparing(record.night, p))
        .collect();
    if record.ready && !record.dying.is_empty() && record.asking.is_none() {
        offers.push(holding(record, open));
    }
    offers.push(offer);
    NarratorParts {
        night: Some(Checklist {
            slots,
            awake,
            parallel: None,
            automation: None,
        }),
        waiting: record
            .held
            .iter()
            .filter_map(|held| waiting(state, held))
            .collect(),
        warnings: Vec::new(),
        offers,
    }
}

/// How the Narrator answers a question that isn't judged.
fn choosing(question: &Question) -> PromptKind {
    let n = question.n;
    let least = if question.optional { 0 } else { n };
    if question.options == [Value::Unit] {
        PromptKind::Acknowledge
    } else if offers_seats(&question.options) {
        PromptKind::ChooseSeats {
            choices: question.options.iter().filter_map(Value::as_seat).collect(),
            least,
            most: n,
        }
    } else {
        PromptKind::ChooseOptions {
            choices: options(&question.options),
            least,
            most: n,
        }
    }
}

fn deciding(question: &Question, holder: SeatId) -> Text {
    let how = kind_name(question.kind);
    let ability = Value::Name(question.key.ability.clone());
    Text::new(format!("night-decide-{how}"))
        .or("night-decide")
        .with(name!("ability"), &ability)
        .with(name!("holder"), &Value::Seat(holder))
}

/// The Narrator's prompt for a question that comes up later tonight.
fn preparing(night: u32, prepared: &Prepared) -> Offer {
    let question = &prepared.question;
    let holder = question.key.holder.unwrap_or(prepared.turn.seat);
    let mut prompt = Prompt::offered(
        format!("prepare-{night}-{}", prepared.id),
        PREPARE,
        choosing(question),
        with_truth(deciding(question, holder), question),
    );
    prompt.hints = hints(question);
    prompt.can_change = true;
    let given = prepared.answer.as_ref();
    prompt.current = given.and_then(|given| answer(given, &question.options));
    let which = BTreeMap::from([(ID, Value::Int(i64::from(prepared.id)))]);
    let mut pass = which.clone();
    pass.insert(PREPARED_ANSWER, Value::Unit);
    if question.optional {
        prompt.pass = Some(Text::new("night-decide-nothing"));
    }
    let reply = Reply::new(PREPARE, Args::Under(PREPARED_ANSWER, which));
    Offer {
        prompt,
        reply: reply.passing(PREPARE, Value::Map(pass)),
    }
}

/// The Narrator's prompt to end the night and tell of its deaths themself.
fn holding(record: &Record, open: usize) -> Offer {
    Offer {
        prompt: Prompt::offered(
            format!("hold-deaths-{}", record.night),
            HOLD_DEATHS,
            PromptKind::Acknowledge,
            Text::new("hold-deaths"),
        ),
        reply: Reply::new(HOLD_DEATHS, Args::Fixed(crate::data::int(open))),
    }
}

/// The Narrator's prompt for what the slot is waiting for them to decide.
fn decision(record: &Record, open: usize, question: &Question) -> Offer {
    let kind = if question.note.is_some() {
        // A judged ability: the Narrator says when they've done what it says, with a note.
        PromptKind::Write {
            most: crate::abilities::NOTE_MOST,
        }
    } else {
        choosing(question)
    };
    let ability = Value::Name(question.key.ability.clone());
    let wording = match (record.asked, question.key.holder) {
        // A seat's question, which the Narrator may answer for it (ADR 0039).
        (Some(seat), holder) => Text::new("night-answer-for")
            .with(name!("ability"), &ability)
            .with(name!("seat"), &Value::Seat(seat))
            .with(name!("holder"), &holder.map_or(Value::Unit, Value::Seat)),
        // One of the game's own rules, which no seat holds (ADR 0032).
        (None, None) => Text::new("night-decide-game").with(name!("ability"), &ability),
        (None, Some(holder)) => deciding(question, holder),
    };
    let wording = with_truth(wording, question);
    let mut prompt = Prompt::asked(
        format!("decide-{}-{}", record.night, open.saturating_add(1)),
        DECIDE,
        kind,
        wording,
    );
    prompt.hints = hints(question);
    if question.optional {
        prompt.pass = Some(Text::new("night-decide-nothing"));
    }
    if question.note == Some(Note::Optional) {
        // Done without a note.
        prompt.pass = Some(Text::new("judge-done"));
    }
    Offer {
        prompt,
        reply: Reply::new(DECIDE, Args::Answer).passing(DECIDE, Value::Unit),
    }
}

/// What the Narrator might weigh up before giving a player an answer: what the table and that
/// player were last told about it ([ADR
/// 0074](../../../../docs/adr/0074-hints-for-the-narrator.md)).
pub(crate) fn hints(question: &Question) -> Vec<Text> {
    let hint = |earlier: &Earlier| {
        let (key, seat) = match earlier.seat {
            None => ("hint-table-told", Value::Unit),
            Some(seat) => ("hint-seat-told", Value::Seat(seat)),
        };
        Text::new(key)
            .with(name!("seat"), &seat)
            .with(name!("value"), &earlier.value)
    };
    question.earlier.iter().map(hint).collect()
}

/// The wording of a prompt for an answer to give a player, with the true one.
pub(crate) fn with_truth(wording: Text, question: &Question) -> Text {
    match &question.truth {
        Some(truth) => wording.with(name!("truth"), truth),
        None => wording,
    }
}

/// Options to pick from, each worded by the value it stands for.
pub(crate) fn options(values: &[Value]) -> Vec<Option_> {
    values
        .iter()
        .enumerate()
        .map(|(index, value)| Option_ {
            id: option_id(index, value),
            wording: Text::new("night-option").with(name!("value"), value),
        })
        .collect()
}

/// The prompt kind for what a woken seat is asked, and the options it offers if they aren't
/// seats. Seats come from the public table. Nothing asked is one seat, as a padded wake gets.
fn asked(ask: Option<&Value>, alive: Vec<SeatId>) -> (PromptKind, Vec<Value>) {
    let n = ask
        .and_then(|a| a.get(&name!("n")))
        .and_then(Value::as_int)
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(1);
    let listed = ask
        .and_then(|a| a.get(&name!("options")))
        .and_then(Value::as_list);
    match listed {
        Some(values) => (
            PromptKind::ChooseOptions {
                choices: options(values),
                least: n,
                most: n,
            },
            values.to_vec(),
        ),
        None => (
            PromptKind::ChooseSeats {
                choices: alive,
                least: n,
                most: n,
            },
            Vec::new(),
        ),
    }
}

/// The choice recorded for a turn: its own, or its group's.
fn choice_for(record: &Record, at: usize) -> Option<&Value> {
    let key = record.leader(at);
    record
        .choices
        .iter()
        .find(|c: &&Choice| c.wake == key)
        .map(|c| &c.target)
}

fn waiting(state: &GameState, held: &Held) -> Option<Waiting> {
    let release = match held.until {
        Until::Slot(_) => name!("slot-end"),
        Until::Dawn => name!("dawn"),
    };
    let told = |about: Subject, fact: &hushfire_engine::id::Fact, value: &Value| Told {
        about,
        fact: fact.clone(),
        value: Detail::from(value),
    };
    match &held.news {
        News::Event(Event::Told {
            seat,
            about,
            fact,
            look: Look { truth, shown, .. },
        }) => Some(Waiting {
            seat: Some(*seat),
            told: told(*about, fact, shown),
            truth: Some(Detail::from(truth)),
            release,
        }),
        News::Event(Event::Announced { about, fact, value }) => Some(Waiting {
            seat: None,
            told: told(*about, fact, value),
            truth: None,
            release,
        }),
        News::Life(seat) if announce_life(state, *seat, None).is_empty() => None,
        News::Life(seat) => Some(Waiting {
            seat: None,
            told: told(
                Subject::Seat(*seat),
                &ALIVE,
                &Value::Bool(is_alive(state, *seat)),
            ),
            truth: None,
            release,
        }),
        News::Event(_) => None,
    }
}

/// The story log's wording for the night's events.
pub(super) fn story(name: &Name, data: &Value) -> Option<Text> {
    let get = |key: &Name| data.get(key).unwrap_or(&Value::Unit);
    if *name == SLOT_OPENED {
        let planning = get(&name!("planning")).as_bool().unwrap_or(false);
        return Some(if planning {
            Text::new("night-planning")
        } else {
            Text::new(SLOT_OPENED.as_str()).with(ROLE, get(&name!("roles")))
        });
    }
    if *name == PACE_CHANGED {
        let parallel = get(&name!("parallel")).as_bool() == Some(true);
        let key = if parallel {
            "pace-together"
        } else {
            "pace-in-turn"
        };
        return Some(Text::new(key));
    }
    if *name == NIGHT_SET {
        let plans = get(&name!("plans")).as_bool() == Some(true);
        let deaths = get(&name!("deaths")).as_name().map_or("told", Name::as_str);
        let plans = if plans { "prepared" } else { "unprepared" };
        return Some(Text::new(format!("night-set-{plans}-{deaths}")));
    }
    if *name == NIGHT_CHANGED {
        let skipped = get(&name!("skipped"));
        let next = get(&name!("next"));
        let none = |roles: &Value| roles.as_list().is_none_or(<[Value]>::is_empty);
        let key = match (none(skipped), none(next)) {
            (true, _) => "night-reordered",
            (false, true) => "night-skips-rest",
            (false, false) => "night-skips",
        };
        return Some(
            Text::new(key)
                .with(name!("skipped"), skipped)
                .with(name!("next"), next),
        );
    }
    if *name == WOKEN {
        // A padded wake isn't part of the story.
        let role = get(&ROLE);
        role.as_name()?;
        let group = read_seats(data.get(&WITH)).len() > 1;
        let key = if group { "woken-together" } else { "woken" };
        return Some(Text::new(key).with(ROLE, role).with(WITH, get(&WITH)));
    }
    if *name == CHOICE_MADE {
        let target = get(&TARGET);
        let key = if *target == Value::Unit {
            "choice-passed"
        } else {
            "choice-made"
        };
        return Some(Text::new(key).with(BY, get(&BY)).with(TARGET, target));
    }
    if *name == crate::abilities::JUDGE_NOTED {
        return Some(crate::abilities::judge_noted_story(data));
    }
    Some(describe::story(name, data))
}

/// A choice's target as an answer: nothing is passing. Options are named as `options` lists
/// them.
fn answer(target: &Value, options: &[Value]) -> Option<Answer> {
    let id = |value: &Value| {
        let found = options.iter().enumerate().find(|(_, o)| *o == value);
        found.map(|(index, option)| option_id(index, option))
    };
    match target {
        Value::Unit => Some(Answer::Pass),
        Value::Seat(seat) => Some(Answer::Seats(vec![*seat])),
        Value::List(items) if items.iter().all(|i| i.as_seat().is_some()) => {
            Some(Answer::Seats(read_seats(Some(target))))
        }
        Value::List(items) => items
            .iter()
            .map(id)
            .collect::<Option<_>>()
            .map(Answer::Options),
        other => id(other).map(|id| Answer::Options(vec![id])),
    }
}
