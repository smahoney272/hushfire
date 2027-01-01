//! Revealing a round: what each kind of round comes to.

use std::collections::BTreeMap;

use hushfire_engine::deadline::DeadlineChange;
use hushfire_engine::event::Event;
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::rng::DetRng;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::data::{seats, set_game};
use crate::records::event;

use super::round::open;
use super::{
    ANSWER, CHOICE_CLOSED, CHOICES, COUNTDOWN_DEADLINE, Choices, DUEL_RESULT, HANDS,
    LIVE_OR_DIE_RESULT, OPEN, POINTING_RESULT, POLL_CLOSED, POLL_RESULT, ROUND, SEAT,
    countdown_running,
};

impl Choices {
    /// Closes the open round: its result, and the round no longer open.
    pub(super) fn reveal(state: &GameState, rng: &mut DetRng) -> Result<Vec<Event>, Refusal> {
        let round = open(state).ok_or(Refusal(name!("no-choice")))?;
        let number = (ROUND, Value::Int(round.number));
        let answers: Vec<(SeatId, Option<&Value>)> = round
            .seats
            .iter()
            .map(|seat| (*seat, round.answer(state, *seat)))
            .collect();
        let who = |wanted: &str| {
            let picked = answers
                .iter()
                .filter(|(_, answer)| {
                    answer.and_then(Value::as_name).map(Name::as_str) == Some(wanted)
                })
                .map(|(seat, _)| *seat)
                .collect::<Vec<_>>();
            seats(&picked)
        };
        let mut events = match round.kind.as_str() {
            "live-or-die" => {
                let live = who("live");
                let all = live.as_list().map_or(0, <[Value]>::len) == round.seats.len();
                vec![
                    event(
                        CHOICES,
                        CHOICE_CLOSED,
                        vec![number.clone()],
                        Visibility::Public,
                    ),
                    event(
                        CHOICES,
                        LIVE_OR_DIE_RESULT,
                        vec![
                            number,
                            (name!("live"), live),
                            (name!("die"), who("die")),
                            (name!("all-live"), Value::Bool(all)),
                        ],
                        Visibility::TruthOnly,
                    ),
                ]
            }
            "poll" => {
                let joined = who("yes");
                let all = joined.as_list().map_or(0, <[Value]>::len) == round.seats.len();
                vec![
                    event(CHOICES, POLL_CLOSED, vec![number.clone()], round.audience()),
                    event(
                        CHOICES,
                        POLL_RESULT,
                        vec![
                            number,
                            (name!("joined"), joined),
                            (name!("declined"), who("no")),
                            (name!("all-joined"), Value::Bool(all)),
                        ],
                        Visibility::TruthOnly,
                    ),
                ]
            }
            "duel" => Self::duel(&answers, number, rng),
            _ => Self::pointing(&answers, number),
        };
        events.push(set_game(OPEN, Value::Unit));
        // Closed early, a countdown stops, so its timer changes nothing.
        if countdown_running(state) {
            events.push(Event::Deadline {
                module: CHOICES,
                deadline: COUNTDOWN_DEADLINE,
                change: DeadlineChange::Ended,
            });
        }
        Ok(events)
    }

    /// Both hands, a missing one played at random, and who won.
    fn duel(
        answers: &[(SeatId, Option<&Value>)],
        number: (Name, Value),
        rng: &mut DetRng,
    ) -> Vec<Event> {
        let all = HANDS;
        let hands: Vec<(SeatId, Name)> = answers
            .iter()
            .map(|(seat, answer)| {
                let hand = answer
                    .and_then(Value::as_name)
                    .or_else(|| rng.choose(&all))
                    .cloned()
                    .unwrap_or(name!("stone"));
                (*seat, hand)
            })
            .collect();
        let winner = match hands.as_slice() {
            [(a, ha), (b, hb)] if beats(ha, hb) => Value::Seat(*a),
            [(a, ha), (b, hb)] if beats(hb, ha) => Value::Seat(*b),
            _ => Value::Unit,
        };
        let played = hands
            .into_iter()
            .map(|(seat, hand)| entry(seat, ANSWER, Value::Name(hand)))
            .collect();
        vec![event(
            CHOICES,
            DUEL_RESULT,
            vec![
                number,
                (name!("hands"), Value::List(played)),
                (name!("winner"), winner),
            ],
            Visibility::Public,
        )]
    }

    /// Who pointed at whom, and who alone was pointed at most.
    fn pointing(answers: &[(SeatId, Option<&Value>)], number: (Name, Value)) -> Vec<Event> {
        let mut counts: BTreeMap<SeatId, usize> = BTreeMap::new();
        let mut points = Vec::new();
        for (seat, answer) in answers {
            if let Some(at) = answer.and_then(Value::as_seat) {
                *counts.entry(at).or_default() += 1;
                points.push(entry(*seat, name!("at"), Value::Seat(at)));
            }
        }
        let top = counts.values().copied().max().unwrap_or(0);
        let leaders: Vec<SeatId> = counts
            .iter()
            .filter(|(_, n)| **n == top)
            .map(|(seat, _)| *seat)
            .collect();
        let most = match leaders.as_slice() {
            [only] => Value::Seat(*only),
            _ => Value::Unit,
        };
        vec![event(
            CHOICES,
            POINTING_RESULT,
            vec![
                number,
                (name!("points"), Value::List(points)),
                (name!("most"), most),
            ],
            Visibility::Public,
        )]
    }
}

/// Whether `hand` beats `other`.
fn beats(hand: &Name, other: &Name) -> bool {
    let at = |h: &Name| HANDS.iter().position(|x| x == h);
    match (at(hand), at(other)) {
        (Some(a), Some(b)) => (a + 1) % HANDS.len() == b,
        _ => false,
    }
}

/// One seat's entry in a result: `{seat, <key>: value}`.
fn entry(seat: SeatId, key: Name, value: Value) -> Value {
    Value::Map(BTreeMap::from([(SEAT, Value::Seat(seat)), (key, value)]))
}
