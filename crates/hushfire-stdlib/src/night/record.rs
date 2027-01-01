//! The night order's working record, kept in the truth layer.
//!
//! Modules have no state of their own: everything they remember is in the game state, written by
//! events, so replays rebuild it. The night order keeps one truth fact on the game,
//! [`RECORD`](super::RECORD), holding tonight's schedule, who was woken, the choices made and the
//! results waiting for a release point, and any question the Narrator has still to answer. Truth
//! facts are seen only by truth viewers, so the record never reaches a player.

use std::collections::BTreeMap;

use hushfire_engine::event::Event;
use hushfire_engine::id::{Fact, Name, SeatId};
use hushfire_engine::language::ast::{Note, PromptKind};
use hushfire_engine::language::events::ABILITIES;
use hushfire_engine::language::run::{ChoiceKey, Choices, Earlier};
use hushfire_engine::layers::{Chooser, Look, Subject};
use hushfire_engine::name;
use hushfire_engine::screen::view::DeathNews;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use super::order::{ID, PREPARED_ANSWER, news_name, read_news as read_death_news};
use super::schedule::Slot;
use crate::data::{int, map};

/// When a held result is released.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Until {
    /// When this slot closes.
    Slot(usize),
    /// At dawn.
    Dawn,
}

/// Something players learn when its release point comes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum News {
    /// An event as it will be published: a seat or everyone is told something, or an ability
    /// raised an event some players see.
    Event(Event),
    /// Whether a seat is alive, as it is when the news comes out. A seat killed and brought back
    /// before then was never known to be dead.
    Life(SeatId),
}

/// A result waiting for its release point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Held {
    pub(crate) until: Until,
    pub(crate) news: News,
}

/// A seat's turn in the open slot. A seat can have several: its own role's, borrowed copies' and
/// a doubled ability's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Wake {
    pub(crate) seat: SeatId,
    /// The step it wakes in, or `None` for a padded wake with nothing to do.
    pub(crate) step: Option<usize>,
    /// The step whose role's abilities it runs, when that isn't `step`: a borrowed copy waking
    /// with its holder's own role.
    pub(crate) from: Option<usize>,
    /// Which of the seat's copies runs, or `None` for every copy it holds.
    pub(crate) copy: Option<usize>,
    /// Whether it acts with the step's group, sharing one choice.
    pub(crate) group: bool,
    /// Whether the seat is owed its first night as the role.
    pub(crate) first: bool,
}

impl Wake {
    /// A turn in `step` with the step's own abilities, every copy, alone.
    pub(crate) fn of(seat: SeatId, step: Option<usize>) -> Self {
        Self {
            seat,
            step,
            from: None,
            copy: None,
            group: false,
            first: false,
        }
    }

    /// The step whose role's abilities it runs.
    pub(crate) fn source(&self) -> Option<usize> {
        self.from.or(self.step)
    }
}

/// A choice made for a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Choice {
    /// The turn, by its place in the slot's wakes. A group's choice is kept under its first
    /// member's.
    pub(crate) wake: usize,
    pub(crate) target: Value,
}

/// One run of an ability copy in a turn of the open slot. The Narrator's answers are kept per
/// firing, because each run counts its own firings from 0: two turns asking the same thing about
/// the same seat in one slot, or two copies run in one turn, would otherwise share an answer.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Firing {
    /// The turn, by its place in the slot's wakes. A group's turn is its first member's. None for
    /// the game's own turn with one of the night's rules.
    pub(crate) wake: Option<usize>,
    /// The ability run.
    pub(crate) ability: Name,
    /// Which of the actor's copies.
    pub(crate) copy: usize,
}

/// A choice an ability is waiting for the Narrator to make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Question {
    /// Where the answer goes.
    pub(crate) key: ChoiceKey,
    pub(crate) kind: PromptKind,
    /// What can be chosen, in canonical order.
    pub(crate) options: Vec<Value>,
    /// How many to choose.
    pub(crate) n: u32,
    /// Whether choosing nothing is allowed.
    pub(crate) optional: bool,
    /// For a judged ability, whether the Narrator writes a note as they say it's done.
    pub(crate) note: Option<Note>,
    /// For an answer to give a player, the true one.
    pub(crate) truth: Option<Value>,
    /// What was already said about it, as hints.
    pub(crate) earlier: Vec<Earlier>,
}

/// Everything the night order remembers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Record {
    /// The current or last night, counting from 1. 0 before the first.
    pub(crate) night: u32,
    /// The open slot, or `None` between nights.
    pub(crate) slot: Option<usize>,
    pub(crate) slots: Vec<Slot>,
    /// The turns in the open slot, padded wakes included.
    pub(crate) woken: Vec<Wake>,
    pub(crate) choices: Vec<Choice>,
    /// The owed first nights seats have had tonight, which they're owed no longer at dawn.
    pub(crate) firsts: Vec<(SeatId, Owed)>,
    pub(crate) held: Vec<Held>,
    /// What the open slot is waiting for the Narrator, or a seat, to decide before it can close,
    /// and for which firing.
    pub(crate) asking: Option<(Firing, Question)>,
    /// The seat the question waiting is asked of, which the Narrator may answer for. `None` when
    /// it's the Narrator's own.
    pub(crate) asked: Option<SeatId>,
    /// What the Narrator has decided for the open slot so far, for each firing.
    pub(crate) decisions: BTreeMap<Firing, Choices>,
    /// Whether the last slot is ready to close, and only stays open for the night's least length.
    pub(crate) ready: bool,
    /// Whether steps choose at the same time where they can, if the Narrator has said.
    pub(crate) parallel: Option<bool>,
    /// Whether each night opens with a step to prepare it, if the Narrator has said.
    pub(crate) plans: Option<bool>,
    /// How the night's deaths are told, if the Narrator has said.
    pub(crate) deaths: Option<DeathNews>,
    /// While the night is ready to end, whose deaths everyone would learn of.
    pub(crate) dying: Vec<SeatId>,
    /// What abilities would ask the Narrator tonight, as things stood before anyone woke, and the answers given.
    pub(crate) prepared: Vec<Prepared>,
}

/// A question of tonight's that the Narrator can answer before anyone wakes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Prepared {
    /// Its number, which nothing else has tonight.
    pub(crate) id: u32,
    /// The turn it comes up in.
    pub(crate) turn: Wake,
    /// Which of the actor's copies asks it.
    pub(crate) copy: usize,
    /// What's asked.
    pub(crate) question: Question,
    /// The answer, once there is one.
    pub(crate) answer: Option<Value>,
}

fn prepared(p: &Prepared) -> Value {
    let mut entries = BTreeMap::from([
        (ID, Value::Int(i64::from(p.id))),
        (WAKE, wake(&p.turn)),
        (COPY, int(p.copy)),
        (QUESTION, question(&p.question)),
    ]);
    if let Some(answer) = &p.answer {
        entries.insert(PREPARED_ANSWER, answer.clone());
    }
    Value::Map(entries)
}

fn read_prepared(v: &Value) -> Option<Prepared> {
    Some(Prepared {
        id: read_u32(v.get(&ID)?)?,
        turn: read_wake(v.get(&WAKE)?)?,
        copy: index(v.get(&COPY)?)?,
        question: read_question(v.get(&QUESTION)?)?,
        answer: v.get(&PREPARED_ANSWER).cloned(),
    })
}

/// What a seat was owed a first night as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Owed {
    /// A role it gained.
    Role(Name),
    /// A granted copy of this ability.
    Copy(Name),
}

const NIGHT: Name = name!("night");
const SLOT: Name = name!("slot");
const SLOTS: Name = name!("slots");
const WOKEN: Name = name!("woken");
const CHOICES: Name = name!("choices");
const HELD: Name = name!("held");
const STEP: Name = name!("step");
const SEAT: Name = name!("seat");
const TARGET: Name = name!("target");
const UNTIL: Name = name!("until");
const KIND: Name = name!("kind");
const ABOUT: Name = name!("about");
const FACT: Name = name!("fact");
const VALUE: Name = name!("value");
const TRUTH: Name = name!("truth");
const EARLIER: Name = name!("earlier");
const SHOWN: Name = name!("shown");
const BY: Name = name!("by");
const POLICY: Name = name!("policy");
const PLANNING: Name = name!("planning");
const DAWN: Name = name!("dawn");
const TELL: Name = name!("tell");
const ANNOUNCE: Name = name!("announce");
const RAISE: Name = name!("raise");
const LIFE: Name = name!("life");
const NAME: Name = name!("name");
const DATA: Name = name!("data");
const SEATS: Name = name!("seats");
const ASKING: Name = name!("asking");
const DECISIONS: Name = name!("decisions");
const READY: Name = name!("ready");
const PARALLEL: Name = name!("parallel");
const PLANS: Name = name!("plans");
const DEATHS: Name = name!("deaths");
const DYING: Name = name!("dying");
const PREPARED: Name = name!("prepared");
const KEY: Name = name!("key");
const ABILITY: Name = name!("ability");
const HOLDER: Name = name!("holder");
const FIRE: Name = name!("fire");
const SITE: Name = name!("site");
const MEMBER: Name = name!("member");
const OPTIONS: Name = name!("options");
const N: Name = name!("n");
const OPTIONAL: Name = name!("optional");
const NOTE: Name = name!("note");
const FROM: Name = name!("from");
const COPY: Name = name!("copy");
const GROUP: Name = name!("group");
const FIRST: Name = name!("first");
const FIRSTS: Name = name!("firsts");
const WAKE: Name = name!("wake");
const FIRING: Name = name!("firing");
const QUESTION: Name = name!("question");
const ROLE: Name = name!("role");

fn index(v: &Value) -> Option<usize> {
    usize::try_from(v.as_int()?).ok()
}

fn opt_seat(seat: Option<SeatId>) -> Value {
    seat.map_or(Value::Unit, Value::Seat)
}

fn subject(s: Subject) -> Value {
    match s {
        Subject::Game => Value::Unit,
        Subject::Seat(seat) => Value::Seat(seat),
    }
}

fn read_subject(v: &Value) -> Option<Subject> {
    match v {
        Value::Unit => Some(Subject::Game),
        Value::Seat(seat) => Some(Subject::Seat(*seat)),
        _ => None,
    }
}

fn chooser(c: &Chooser) -> Value {
    match c {
        Chooser::Truth => Value::Name(name!("truth")),
        Chooser::Appearance => Value::Name(name!("appearance")),
        Chooser::Facilitator => Value::Name(name!("facilitator")),
        Chooser::Random => Value::Name(name!("random")),
        Chooser::Policy(policy) => map([(POLICY, Value::Name(policy.clone()))]),
    }
}

fn read_chooser(v: &Value) -> Option<Chooser> {
    if let Some(policy) = v.get(&POLICY) {
        return Some(Chooser::Policy(policy.as_name()?.clone()));
    }
    Some(match v.as_name()?.as_str() {
        "truth" => Chooser::Truth,
        "appearance" => Chooser::Appearance,
        "facilitator" => Chooser::Facilitator,
        "random" => Chooser::Random,
        _ => return None,
    })
}

const KINDS: [(PromptKind, Name); 7] = [
    (PromptKind::Pick, name!("pick")),
    (PromptKind::FalseInfo, name!("false-info")),
    (PromptKind::Info, name!("info")),
    (PromptKind::Might, name!("might")),
    (PromptKind::Judge, name!("judge")),
    (PromptKind::Author, name!("author")),
    (PromptKind::Assign, name!("assign")),
];

/// A prompt kind's name, as packs write it.
pub(crate) fn kind_name(kind: PromptKind) -> Name {
    let found = KINDS.into_iter().find(|(k, _)| *k == kind);
    found.map_or(name!("pick"), |(_, name)| name)
}

fn read_kind(v: &Value) -> Option<PromptKind> {
    let name = v.as_name()?;
    let found = KINDS.into_iter().find(|(_, n)| n == name);
    found.map(|(kind, _)| kind)
}

fn key(key: &ChoiceKey) -> Value {
    let site = key.site.iter().map(|n| Value::Int(i64::from(*n))).collect();
    map([
        (ABILITY, Value::Name(key.ability.clone())),
        (HOLDER, opt_seat(key.holder)),
        (FIRE, Value::Int(i64::from(key.fire))),
        (SITE, Value::List(site)),
        (MEMBER, opt_seat(key.member)),
    ])
}

fn read_u32(v: &Value) -> Option<u32> {
    u32::try_from(v.as_int()?).ok()
}

fn read_key(v: &Value) -> Option<ChoiceKey> {
    Some(ChoiceKey {
        ability: v.get(&ABILITY)?.as_name()?.clone(),
        holder: match v.get(&HOLDER)? {
            Value::Unit => None,
            other => Some(other.as_seat()?),
        },
        fire: read_u32(v.get(&FIRE)?)?,
        site: v
            .get(&SITE)?
            .as_list()?
            .iter()
            .map(read_u32)
            .collect::<Option<_>>()?,
        member: match v.get(&MEMBER)? {
            Value::Unit => None,
            other => Some(other.as_seat()?),
        },
    })
}

/// Answers given to an ability's prompts, as a value for the truth layer.
pub(crate) fn choices_value(choices: &Choices) -> Value {
    Value::List(
        choices
            .0
            .iter()
            .map(|(k, v)| map([(KEY, key(k)), (VALUE, v.clone())]))
            .collect(),
    )
}

/// Answers written by [`choices_value`].
pub(crate) fn read_choices(v: &Value) -> Option<Choices> {
    Some(Choices(
        v.as_list()?
            .iter()
            .map(|d| Some((read_key(d.get(&KEY)?)?, d.get(&VALUE)?.clone())))
            .collect::<Option<_>>()?,
    ))
}

fn firing(f: &Firing) -> Value {
    map([
        (WAKE, f.wake.map_or(Value::Unit, int)),
        (ABILITY, Value::Name(f.ability.clone())),
        (COPY, int(f.copy)),
    ])
}

fn read_firing(v: &Value) -> Option<Firing> {
    Some(Firing {
        wake: match v.get(&WAKE)? {
            Value::Unit => None,
            wake => Some(index(wake)?),
        },
        ability: v.get(&ABILITY)?.as_name()?.clone(),
        copy: index(v.get(&COPY)?)?,
    })
}

fn asking((f, q): &(Firing, Question), asked: Option<SeatId>) -> Value {
    match asked {
        None => map([(FIRING, firing(f)), (QUESTION, question(q))]),
        Some(seat) => map([
            (FIRING, firing(f)),
            (QUESTION, question(q)),
            (SEAT, Value::Seat(seat)),
        ]),
    }
}

/// The question waiting, and the seat it's asked of, if not the Narrator.
fn read_asking(v: &Value) -> Option<((Firing, Question), Option<SeatId>)> {
    let asked = match v.get(&SEAT) {
        None => None,
        Some(seat) => Some(seat.as_seat()?),
    };
    Some((
        (
            read_firing(v.get(&FIRING)?)?,
            read_question(v.get(&QUESTION)?)?,
        ),
        asked,
    ))
}

fn decisions(decisions: &BTreeMap<Firing, Choices>) -> Value {
    let entries = decisions
        .iter()
        .map(|(f, c)| map([(FIRING, firing(f)), (VALUE, choices_value(c))]));
    Value::List(entries.collect())
}

fn read_decisions(v: &Value) -> Option<BTreeMap<Firing, Choices>> {
    v.as_list()?
        .iter()
        .map(|d| Some((read_firing(d.get(&FIRING)?)?, read_choices(d.get(&VALUE)?)?)))
        .collect()
}

pub(crate) fn question(q: &Question) -> Value {
    let mut value = map([
        (KEY, key(&q.key)),
        (KIND, Value::Name(kind_name(q.kind))),
        (OPTIONS, Value::List(q.options.clone())),
        (N, Value::Int(i64::from(q.n))),
        (OPTIONAL, Value::Bool(q.optional)),
    ]);
    // Only a judged ability's question has a note, so every other question is kept as it was.
    if let (Value::Map(entries), Some(note)) = (&mut value, q.note) {
        entries.insert(NOTE, Value::Name(note_name(note)));
    }
    // Only an answer to give a player has a true one.
    if let (Value::Map(entries), Some(truth)) = (&mut value, &q.truth) {
        entries.insert(TRUTH, truth.clone());
    }
    // And only one about something they've heard of before has hints.
    if let (Value::Map(entries), false) = (&mut value, q.earlier.is_empty()) {
        let told = q.earlier.iter().map(|e| {
            let seat = e.seat.map_or(Value::Unit, Value::Seat);
            map([(SEAT, seat), (VALUE, e.value.clone())])
        });
        entries.insert(EARLIER, Value::List(told.collect()));
    }
    value
}

fn note_name(note: Note) -> Name {
    match note {
        Note::Optional => name!("optional"),
        Note::Required => name!("required"),
    }
}

/// A question's note, or `Err` if it's written but isn't one.
fn read_note(v: Option<&Value>) -> Result<Option<Note>, ()> {
    let Some(v) = v else {
        return Ok(None);
    };
    match v.as_name().map(Name::as_str) {
        Some("optional") => Ok(Some(Note::Optional)),
        Some("required") => Ok(Some(Note::Required)),
        _ => Err(()),
    }
}

pub(crate) fn read_question(v: &Value) -> Option<Question> {
    Some(Question {
        key: read_key(v.get(&KEY)?)?,
        kind: read_kind(v.get(&KIND)?)?,
        options: v.get(&OPTIONS)?.as_list()?.to_vec(),
        n: read_u32(v.get(&N)?)?,
        optional: v.get(&OPTIONAL)?.as_bool()?,
        note: read_note(v.get(&NOTE)).ok()?,
        truth: v.get(&TRUTH).cloned(),
        earlier: match v.get(&EARLIER) {
            Some(told) => told
                .as_list()?
                .iter()
                .map(read_earlier)
                .collect::<Option<_>>()?,
            None => Vec::new(),
        },
    })
}

fn read_earlier(v: &Value) -> Option<Earlier> {
    Some(Earlier {
        seat: match v.get(&SEAT)? {
            Value::Unit => None,
            seat => Some(seat.as_seat()?),
        },
        value: v.get(&VALUE)?.clone(),
    })
}

fn news(news: &News) -> Value {
    match news {
        News::Life(seat) => map([(KIND, Value::Name(LIFE)), (SEAT, Value::Seat(*seat))]),
        News::Event(Event::Told {
            seat,
            about,
            fact,
            look,
        }) => map([
            (KIND, Value::Name(TELL)),
            (SEAT, Value::Seat(*seat)),
            (ABOUT, subject(*about)),
            (FACT, Value::Name(fact.0.clone())),
            (TRUTH, look.truth.clone()),
            (SHOWN, look.shown.clone()),
            (BY, chooser(&look.chosen_by)),
        ]),
        News::Event(Event::Announced { about, fact, value }) => map([
            (KIND, Value::Name(ANNOUNCE)),
            (ABOUT, subject(*about)),
            (FACT, Value::Name(fact.0.clone())),
            (VALUE, value.clone()),
        ]),
        News::Event(Event::Module {
            name,
            data,
            visibility,
            ..
        }) => map([
            (KIND, Value::Name(RAISE)),
            (NAME, Value::Name(name.clone())),
            (DATA, data.clone()),
            (SEATS, audience(visibility)),
        ]),
        // Only what players learn is held; anything else takes effect at once.
        News::Event(_) => Value::Unit,
    }
}

/// Who sees an event an ability raised: some seats, or unit for everyone.
fn audience(visibility: &Visibility) -> Value {
    match visibility {
        Visibility::Seats(seats) => Value::List(seats.iter().copied().map(Value::Seat).collect()),
        Visibility::Public | Visibility::TruthOnly => Value::Unit,
    }
}

fn read_news(v: &Value) -> Option<News> {
    let about = || read_subject(v.get(&ABOUT)?);
    let fact = || Some(Fact(v.get(&FACT)?.as_name()?.clone()));
    Some(match v.get(&KIND)?.as_name()?.as_str() {
        "life" => News::Life(v.get(&SEAT)?.as_seat()?),
        "tell" => News::Event(Event::Told {
            seat: v.get(&SEAT)?.as_seat()?,
            about: about()?,
            fact: fact()?,
            look: Look {
                truth: v.get(&TRUTH)?.clone(),
                shown: v.get(&SHOWN)?.clone(),
                chosen_by: read_chooser(v.get(&BY)?)?,
            },
        }),
        "announce" => News::Event(Event::Announced {
            about: about()?,
            fact: fact()?,
            value: v.get(&VALUE)?.clone(),
        }),
        "raise" => News::Event(Event::Module {
            module: ABILITIES,
            name: v.get(&NAME)?.as_name()?.clone(),
            data: v.get(&DATA)?.clone(),
            visibility: match v.get(&SEATS)? {
                Value::List(seats) => {
                    Visibility::Seats(seats.iter().filter_map(Value::as_seat).collect())
                }
                _ => Visibility::Public,
            },
        }),
        _ => return None,
    })
}

impl Record {
    /// The turns acting together with turn `at`, itself included: just `at` unless it's in a
    /// group.
    pub(crate) fn group_wakes(&self, at: usize) -> Vec<usize> {
        let Some(wake) = self.woken.get(at) else {
            return Vec::new();
        };
        if !wake.group {
            return vec![at];
        }
        let together = |w: &Wake| w.group && w.step == wake.step;
        (0..self.woken.len())
            .filter(|&i| self.woken.get(i).is_some_and(together))
            .collect()
    }

    /// The seats acting together with turn `at`, in the order they woke.
    pub(crate) fn group(&self, at: usize) -> Vec<SeatId> {
        let wakes = self.group_wakes(at).into_iter();
        wakes
            .filter_map(|i| self.woken.get(i))
            .map(|w| w.seat)
            .collect()
    }

    /// The turn that acts, and keeps the choice, for turn `at`: the first of its group.
    pub(crate) fn leader(&self, at: usize) -> usize {
        self.group_wakes(at).first().copied().unwrap_or(at)
    }

    /// Which of its seat's turns in the slot turn `at` is, counting from 0.
    pub(crate) fn turn(&self, at: usize) -> usize {
        let Some(wake) = self.woken.get(at) else {
            return 0;
        };
        let earlier = self.woken.get(..at).unwrap_or_default();
        earlier.iter().filter(|w| w.seat == wake.seat).count()
    }

    pub(crate) fn to_value(&self) -> Value {
        let slots = self
            .slots
            .iter()
            .map(|slot| match slot {
                Slot::Planning => Value::Name(PLANNING),
                Slot::Steps(steps) => Value::List(steps.iter().copied().map(int).collect()),
            })
            .collect();
        let woken = self.woken.iter().map(wake).collect();
        let choices = self
            .choices
            .iter()
            .map(|c| map([(WAKE, int(c.wake)), (TARGET, c.target.clone())]))
            .collect();
        let firsts = self
            .firsts
            .iter()
            .map(|(seat, owed)| {
                let (key, name) = match owed {
                    Owed::Role(role) => (ROLE, role),
                    Owed::Copy(ability) => (ABILITY, ability),
                };
                map([(SEAT, Value::Seat(*seat)), (key, Value::Name(name.clone()))])
            })
            .collect();
        let held = self
            .held
            .iter()
            .map(|h| {
                map([
                    (
                        UNTIL,
                        match h.until {
                            Until::Slot(slot) => int(slot),
                            Until::Dawn => Value::Name(DAWN),
                        },
                    ),
                    (VALUE, news(&h.news)),
                ])
            })
            .collect();
        let mut record = BTreeMap::from([
            (NIGHT, Value::Int(i64::from(self.night))),
            (SLOT, self.slot.map_or(Value::Unit, int)),
            (SLOTS, Value::List(slots)),
            (WOKEN, Value::List(woken)),
            (CHOICES, Value::List(choices)),
            (FIRSTS, Value::List(firsts)),
            (HELD, Value::List(held)),
            (
                ASKING,
                self.asking
                    .as_ref()
                    .map_or(Value::Unit, |a| asking(a, self.asked)),
            ),
            (DECISIONS, decisions(&self.decisions)),
        ]);
        if self.ready {
            record.insert(READY, Value::Bool(true));
        }
        if let Some(parallel) = self.parallel {
            record.insert(PARALLEL, Value::Bool(parallel));
        }
        if let Some(plans) = self.plans {
            record.insert(PLANS, Value::Bool(plans));
        }
        if let Some(deaths) = self.deaths {
            record.insert(DEATHS, Value::Name(news_name(deaths)));
        }
        if !self.dying.is_empty() {
            let dying = self.dying.iter().copied().map(Value::Seat);
            record.insert(DYING, Value::List(dying.collect()));
        }
        if !self.prepared.is_empty() {
            let all = self.prepared.iter().map(prepared);
            record.insert(PREPARED, Value::List(all.collect()));
        }
        Value::Map(record)
    }

    /// Reads a record written by [`Record::to_value`]. `None` if it isn't one.
    pub(crate) fn from_value(v: &Value) -> Option<Self> {
        let night = u32::try_from(v.get(&NIGHT)?.as_int()?).ok()?;
        let slot = match v.get(&SLOT)? {
            Value::Unit => None,
            other => Some(index(other)?),
        };
        let slots = v
            .get(&SLOTS)?
            .as_list()?
            .iter()
            .map(|s| match s {
                Value::Name(n) if *n == PLANNING => Some(Slot::Planning),
                Value::List(steps) => steps
                    .iter()
                    .map(index)
                    .collect::<Option<_>>()
                    .map(Slot::Steps),
                _ => None,
            })
            .collect::<Option<_>>()?;
        let woken = v
            .get(&WOKEN)?
            .as_list()?
            .iter()
            .map(read_wake)
            .collect::<Option<_>>()?;
        let choices = v
            .get(&CHOICES)?
            .as_list()?
            .iter()
            .map(|c| {
                Some(Choice {
                    wake: index(c.get(&WAKE)?)?,
                    target: c.get(&TARGET)?.clone(),
                })
            })
            .collect::<Option<_>>()?;
        let firsts = match v.get(&FIRSTS) {
            None => Vec::new(),
            Some(list) => list
                .as_list()?
                .iter()
                .map(|f| {
                    let owed = match f.get(&ROLE) {
                        Some(role) => Owed::Role(role.as_name()?.clone()),
                        None => Owed::Copy(f.get(&ABILITY)?.as_name()?.clone()),
                    };
                    Some((f.get(&SEAT)?.as_seat()?, owed))
                })
                .collect::<Option<_>>()?,
        };
        let held = v.get(&HELD)?.as_list()?.iter().map(read_held);
        let held = held.collect::<Option<_>>()?;
        // Records from before the Narrator could be asked have neither.
        let (asking, asked) = match v.get(&ASKING) {
            None | Some(Value::Unit) => (None, None),
            Some(q) => {
                let (asking, asked) = read_asking(q)?;
                (Some(asking), asked)
            }
        };
        let decisions = match v.get(&DECISIONS) {
            None => BTreeMap::new(),
            Some(list) => read_decisions(list)?,
        };
        let deaths = match v.get(&DEATHS) {
            None => None,
            Some(news) => Some(read_death_news(news.as_name()?)?),
        };
        let dying = v.get(&DYING).and_then(Value::as_list).unwrap_or_default();
        let ready = v.get(&PREPARED).and_then(Value::as_list);
        let ready = ready.unwrap_or_default().iter().map(read_prepared);
        Some(Self {
            plans: v.get(&PLANS).and_then(Value::as_bool),
            deaths,
            dying: dying.iter().map(Value::as_seat).collect::<Option<_>>()?,
            prepared: ready.collect::<Option<_>>()?,
            night,
            slot,
            slots,
            woken,
            choices,
            firsts,
            held,
            asking,
            asked,
            decisions,
            ready: v.get(&READY) == Some(&Value::Bool(true)),
            parallel: v.get(&PARALLEL).and_then(Value::as_bool),
        })
    }
}

/// Reads something waiting to be told.
fn read_held(h: &Value) -> Option<Held> {
    let until = match h.get(&UNTIL)? {
        Value::Name(n) if *n == DAWN => Until::Dawn,
        other => Until::Slot(index(other)?),
    };
    Some(Held {
        until,
        news: read_news(h.get(&VALUE)?)?,
    })
}

/// A turn as the truth layer keeps it. What's usual is left out.
fn wake(w: &Wake) -> Value {
    let mut entries = std::collections::BTreeMap::from([
        (STEP, w.step.map_or(Value::Unit, int)),
        (SEAT, Value::Seat(w.seat)),
    ]);
    if let Some(from) = w.from {
        entries.insert(FROM, int(from));
    }
    if let Some(copy) = w.copy {
        entries.insert(COPY, int(copy));
    }
    if w.group {
        entries.insert(GROUP, Value::Bool(true));
    }
    if w.first {
        entries.insert(FIRST, Value::Bool(true));
    }
    Value::Map(entries)
}

fn read_wake(v: &Value) -> Option<Wake> {
    let step = match v.get(&STEP)? {
        Value::Unit => None,
        other => Some(index(other)?),
    };
    let optional = |key: &Name| v.get(key).map(index);
    let flag = |key: &Name| v.get(key).and_then(Value::as_bool).unwrap_or(false);
    Some(Wake {
        seat: v.get(&SEAT)?.as_seat()?,
        step,
        from: optional(&FROM).map_or(Some(None), |i| i.map(Some))?,
        copy: optional(&COPY).map_or(Some(None), |i| i.map(Some))?,
        group: flag(&GROUP),
        first: flag(&FIRST),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice_key(fire: u32) -> ChoiceKey {
        ChoiceKey {
            ability: name!("watcher-looks"),
            holder: Some(SeatId(3)),
            fire,
            site: vec![0, 2],
            member: None,
        }
    }

    fn firing_of(wake: usize) -> Firing {
        Firing {
            wake: Some(wake),
            ability: name!("watcher-looks"),
            copy: 1,
        }
    }

    #[test]
    fn every_prompt_kind_has_a_name() {
        for (kind, _) in KINDS {
            assert_eq!(read_kind(&Value::Name(kind_name(kind))), Some(kind));
        }
    }

    #[test]
    fn a_record_keeps_whether_the_night_is_ready_and_its_pace() {
        for parallel in [None, Some(false), Some(true)] {
            let record = Record {
                ready: parallel.is_some(),
                parallel,
                ..Record::default()
            };
            assert_eq!(Record::from_value(&record.to_value()), Some(record));
        }
    }

    #[test]
    fn a_record_survives_the_round_trip_through_the_truth_layer() {
        let said = |seat, value| Earlier { seat, value };
        let record = Record {
            night: 2,
            slot: Some(1),
            slots: vec![Slot::Planning, Slot::Steps(vec![0, 2])],
            woken: vec![
                Wake::of(SeatId(3), Some(0)),
                Wake {
                    seat: SeatId(3),
                    step: Some(0),
                    from: Some(2),
                    copy: Some(1),
                    group: true,
                    first: true,
                },
                Wake::of(SeatId(1), None),
            ],
            choices: vec![
                Choice {
                    wake: 0,
                    target: Value::Seat(SeatId(1)),
                },
                Choice {
                    wake: 1,
                    target: Value::Unit,
                },
            ],
            firsts: vec![
                (SeatId(3), Owed::Role(name!("watcher"))),
                (SeatId(1), Owed::Copy(name!("watcher-looks"))),
            ],
            held: vec![
                Held {
                    until: Until::Slot(1),
                    news: News::Event(Event::Told {
                        seat: SeatId(3),
                        about: Subject::Seat(SeatId(1)),
                        fact: Fact(name!("team")),
                        look: Look {
                            truth: Value::Name(name!("hidden")),
                            shown: Value::Name(name!("open")),
                            chosen_by: Chooser::Policy(name!("most-misleading")),
                        },
                    }),
                },
                Held {
                    until: Until::Dawn,
                    news: News::Event(Event::Announced {
                        about: Subject::Seat(SeatId(1)),
                        fact: Fact(name!("alive")),
                        value: Value::Bool(false),
                    }),
                },
                Held {
                    until: Until::Dawn,
                    news: News::Life(SeatId(2)),
                },
                Held {
                    until: Until::Dawn,
                    news: News::Event(Event::Module {
                        module: ABILITIES,
                        name: name!("howl"),
                        data: Value::Int(1),
                        visibility: Visibility::Public,
                    }),
                },
                Held {
                    until: Until::Dawn,
                    news: News::Event(Event::Module {
                        module: ABILITIES,
                        name: name!("whisper"),
                        data: Value::Unit,
                        visibility: Visibility::seat(SeatId(1)),
                    }),
                },
            ],
            asking: Some((
                firing_of(1),
                Question {
                    key: choice_key(1),
                    kind: PromptKind::FalseInfo,
                    options: vec![Value::Name(name!("open"))],
                    n: 1,
                    optional: false,
                    note: Some(Note::Required),
                    truth: Some(Value::Name(name!("shut"))),
                    earlier: vec![
                        said(None, Value::Int(2)),
                        said(Some(SeatId(1)), Value::Name(name!("shut"))),
                    ],
                },
            )),
            asked: Some(SeatId(3)),
            decisions: BTreeMap::from([(
                firing_of(0),
                Choices(BTreeMap::from([(choice_key(0), Value::Seat(SeatId(2)))])),
            )]),
            ..Record::default()
        };
        assert_eq!(Record::from_value(&record.to_value()), Some(record));
    }

    #[test]
    fn choosers_survive_the_round_trip() {
        for c in [
            Chooser::Truth,
            Chooser::Appearance,
            Chooser::Facilitator,
            Chooser::Random,
            Chooser::Policy(name!("most-misleading")),
        ] {
            assert_eq!(read_chooser(&chooser(&c)), Some(c));
        }
    }

    #[test]
    fn only_a_judged_abilitys_question_keeps_a_note() {
        let mut q = Question {
            key: choice_key(1),
            kind: PromptKind::Judge,
            options: vec![Value::Unit],
            n: 1,
            optional: false,
            note: None,
            truth: None,
            earlier: Vec::new(),
        };
        // Every other question is kept exactly as it was before notes.
        assert_eq!(question(&q).get(&NOTE), None);
        assert_eq!(read_question(&question(&q)), Some(q.clone()));
        for note in [Note::Optional, Note::Required] {
            q.note = Some(note);
            assert_eq!(read_question(&question(&q)), Some(q.clone()));
        }
        let Value::Map(mut wrong) = question(&q) else {
            unreachable!("a question is a map");
        };
        wrong.insert(NOTE, Value::Name(name!("sometimes")));
        assert_eq!(read_question(&Value::Map(wrong)), None);
    }

    #[test]
    fn anything_else_is_not_a_record() {
        assert_eq!(Record::from_value(&Value::Unit), None);
        assert_eq!(Record::from_value(&Value::Int(1)), None);
    }
}
