//! Opening a vote and casting ballots: who votes, in what order, and what each ballot weighs.

use std::collections::BTreeMap;

use hushfire_engine::event::Event;
use hushfire_engine::id::SeatId;
use hushfire_engine::input::Actor;
use hushfire_engine::language::rules::Capability;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::rng::DetRng;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::data::{map, seats};
use crate::day::{seat_fact, shown_alive};
use crate::states::Withheld;

use super::settings::{Ballots, DeadVotes, Needed, Order};
use super::state::OpenVote;
use super::{
    AMONG, BALLOT, BALLOT_CAST, BALLOT_RECORDED, BY, Ballot, MAY_VOTE, MUST_VOTE, NEEDED,
    NEEDED_QUERY, NOMINEE, OPEN, Run, SEAT, SPENDS, SPENT_IN_SECRET, VOTE, VOTE_BALLOT, VOTE_KEY,
    VOTE_OPENED, VOTE_REQUIRED, VOTE_TURN, VOTE_WEIGHT, VOTED, VOTERS,
};

impl Run<'_> {
    /// Who may vote now, in the order they vote in. The list is public.
    ///
    /// With secret ballots, a dead player whose votes are spent stays on it, so that nobody
    /// can tell from the list or the turns that they voted yes. They may still vote no
    /// ([`Self::vote`] refuses only a ballot that would spend the vote again). A vote spent on a
    /// day with secret ballots keeps them on it on later days too.
    pub(super) fn voters(&self, nominee: Option<SeatId>) -> Vec<SeatId> {
        let state = &self.now();
        let eligible = |seat: &SeatId| {
            shown_alive(state, *seat)
                || self.granted_dead(*seat, &VOTE_WEIGHT.0)
                || self.votes_left(state, *seat) != Some(0)
                || seat_fact(state, *seat, &SPENT_IN_SECRET) == &Value::Bool(true)
                || self.settings.dead_votes != DeadVotes::None
                    && self.day.ballots == Ballots::Secret
        };
        let mut voters: Vec<SeatId> = state.seats.iter().copied().filter(eligible).collect();
        let barred = self.barred(&voters);
        let withheld = Withheld::of(self.rules, state);
        voters.retain(|s| !barred.contains(s) && withheld.leaves(*s, Capability::Vote));
        if self.settings.order == Order::Round
            && let Some(nominee) = nominee
        {
            // Round the circle from the seat after the nominee, so the nominee votes last.
            let after = voters.iter().filter(|s| **s <= nominee).count();
            voters.rotate_left(after);
        }
        voters
    }

    /// Of these seats, those abilities say may not vote: [`MAY_VOTE`] answered false.
    fn barred(&self, seats: &[SeatId]) -> Vec<SeatId> {
        let barred = self.with_table(&[], |table| {
            let no = |seat: &&SeatId| {
                table.query(&MAY_VOTE, vec![Value::Seat(**seat)]) == Some(Value::Bool(false))
            };
            Some(seats.iter().filter(no).copied().collect())
        });
        barred.unwrap_or_default()
    }

    /// Of these voters, those who must cast a ballot that counts: what abilities answer
    /// [`MUST_VOTE`], or the seat's fact. Nobody is made to spend a vote they no longer have.
    fn required(&self, voters: &[SeatId]) -> Vec<SeatId> {
        let state = self.now();
        let asked = self.with_table(&[], |table| {
            let answer = |seat: &SeatId| {
                let answer = table.query(&MUST_VOTE.0, vec![Value::Seat(*seat)])?;
                Some((*seat, answer.as_bool()?))
            };
            Some(voters.iter().filter_map(answer).collect())
        });
        let asked: BTreeMap<SeatId, bool> = asked.unwrap_or_default();
        let must = |seat: &SeatId| {
            let fact = seat_fact(&state, *seat, &MUST_VOTE).as_bool();
            asked.get(seat).copied().or(fact) == Some(true)
        };
        let spent = |seat: &SeatId| {
            !shown_alive(&state, *seat)
                && self.used_up_votes(&state, *seat)
                && !self.granted_dead(*seat, &VOTE_WEIGHT.0)
        };
        let required = voters.iter().copied();
        required.filter(|s| must(s) && !spent(s)).collect()
    }

    /// What a vote opening now takes to pass, when abilities say other than the settings.
    fn needed_now(&self) -> Option<Needed> {
        self.with_table(&[], |table| table.query(&NEEDED_QUERY, Vec::new()))
            .as_ref()
            .and_then(Needed::read)
            .filter(|needed| *needed != self.settings.needed)
    }

    pub(super) fn open(&mut self, nominee: Option<SeatId>, by: Option<SeatId>, rng: &mut DetRng) {
        let open = self.new_vote(nominee, by);
        self.begin(open, rng);
    }

    pub(super) fn new_vote(&self, nominee: Option<SeatId>, by: Option<SeatId>) -> OpenVote {
        let voters = self.voters(nominee);
        OpenVote {
            nominee,
            by,
            must: self.required(&voters),
            voters,
            turn: 0,
            ballots: BTreeMap::new(),
            exile: false,
            needed: self.needed_now(),
            among: None,
        }
    }

    pub(super) fn begin(&mut self, open: OpenVote, rng: &mut DetRng) {
        self.truth(Subject::Game, OPEN, open.to_value());
        let mut data = vec![(VOTERS, seats(&open.voters))];
        data.extend(open.nominee.map(|s| (NOMINEE, Value::Seat(s))));
        data.extend(open.by.map(|s| (BY, Value::Seat(s))));
        data.extend(open.needed.map(|n| (NEEDED, n.to_value())));
        data.extend(open.among.as_ref().map(|among| (AMONG, seats(among))));
        self.publish(VOTE_OPENED, map(data));
        for seat in &open.must {
            self.events.push(Event::Module {
                module: VOTE,
                name: VOTE_REQUIRED,
                data: map([(SEAT, Value::Seat(*seat))]),
                visibility: Visibility::seat(*seat),
            });
        }
        self.after_ballot(open, rng);
    }

    pub(super) fn vote(
        &mut self,
        actor: &Actor,
        args: &Value,
        rng: &mut DetRng,
    ) -> Result<(), Refusal> {
        let mut open = self.day.open.take().ok_or(Refusal(name!("no-vote-open")))?;
        let (seat, ballot) = match actor {
            Actor::Seat(seat) => (*seat, args),
            Actor::Facilitator => (
                args.get(&SEAT)
                    .and_then(Value::as_seat)
                    .ok_or(Refusal(name!("bad-ballot")))?,
                args.get(&VOTE_KEY).unwrap_or(&Value::Unit),
            ),
            Actor::Host | Actor::Policy(_) => return Err(Refusal(name!("not-allowed"))),
        };
        if !open.voters.contains(&seat) {
            return Err(Refusal(name!("cant-vote")));
        }
        // A dead player with no votes left (still a voter only under secret ballots) may
        // cast only a ballot that doesn't count: a no, or nobody, which is open to them even
        // when the settings don't allow skipping, so they always have something to cast.
        let spent = !shown_alive(self.state, seat)
            && self.used_up_votes(self.state, seat)
            && !self.granted_dead(seat, &VOTE_WEIGHT.0);
        let ballot = match Ballot::from_value(ballot) {
            Some(Ballot::Skip) if spent => Ballot::Skip,
            _ => self.check_ballot(&open, ballot)?,
        };
        if open.must.contains(&seat) && !ballot.spends() {
            return Err(Refusal(name!("must-vote")));
        }
        if spent && ballot.spends() {
            return Err(Refusal(name!("dead-vote-spent")));
        }
        if open.ballots.contains_key(&seat) && !self.settings.change_votes {
            return Err(Refusal(name!("already-voted")));
        }
        if self.settings.order == Order::Round && open.voters.get(open.turn) != Some(&seat) {
            return Err(Refusal(name!("not-your-turn")));
        }
        self.cast(&mut open, seat, ballot, rng);
        if self.day.done {
            // An ability executed someone, which ends the vote uncounted.
            self.discard(&open);
            return Ok(());
        }
        if self.settings.order == Order::Round {
            open.turn = open.turn.saturating_add(1);
        }
        self.after_ballot(open, rng);
        Ok(())
    }

    /// Records a ballot, and tells whoever sees it.
    fn cast(&mut self, open: &mut OpenVote, seat: SeatId, ballot: Ballot, rng: &mut DetRng) {
        open.ballots.insert(seat, ballot);
        self.truth(Subject::Seat(seat), VOTE_BALLOT, ballot.to_value());
        match self.day.ballots {
            Ballots::Open => self.publish(
                BALLOT_CAST,
                map([(SEAT, Value::Seat(seat)), (VOTE_KEY, ballot.to_value())]),
            ),
            Ballots::HiddenUntilClose | Ballots::Secret => {
                self.publish(VOTED, map([(SEAT, Value::Seat(seat))]));
                // The voter is told when this ballot spends one of their votes as a dead player, so
                // their screen can tell it from a vote that abilities grant them.
                let mut data = vec![(VOTE_KEY, ballot.to_value())];
                if self.uses_a_vote(seat, ballot) {
                    data.push((SPENDS, Value::Bool(true)));
                }
                self.events.push(Event::Module {
                    module: VOTE,
                    name: BALLOT_RECORDED,
                    data: map(data),
                    visibility: Visibility::seat(seat),
                });
            }
        }
        let heard = map([(SEAT, Value::Seat(seat)), (VOTE_KEY, ballot.to_value())]);
        self.raise(BALLOT, heard, Visibility::TruthOnly, rng);
    }

    /// Casts a yes for whoever must vote and hasn't, as a vote on a nominee closes.
    pub(super) fn cast_required(&mut self, open: &mut OpenVote, rng: &mut DetRng) {
        if open.nominee.is_none() {
            return;
        }
        for seat in open.must.clone() {
            if !open.ballots.contains_key(&seat) && !self.day.done {
                self.cast(open, seat, Ballot::Yes, rng);
            }
        }
    }

    /// Ends a vote without counting it.
    pub(super) fn discard(&mut self, open: &OpenVote) {
        for seat in open.ballots.keys() {
            self.truth(Subject::Seat(*seat), VOTE_BALLOT, Value::Unit);
        }
        self.truth(Subject::Game, OPEN, Value::Unit);
    }

    fn check_ballot(&self, open: &OpenVote, value: &Value) -> Result<Ballot, Refusal> {
        let ballot = Ballot::from_value(value).ok_or(Refusal(name!("bad-ballot")))?;
        let on_nominee = open.nominee.is_some();
        let allowed = match ballot {
            Ballot::Skip => self.settings.skip,
            Ballot::Yes | Ballot::No => on_nominee,
            Ballot::For(seat) => {
                let between = open.among.as_ref().is_none_or(|a| a.contains(&seat));
                !on_nominee && between && self.state.has_seat(seat) && shown_alive(self.state, seat)
            }
        };
        if allowed {
            Ok(ballot)
        } else {
            Err(Refusal(name!("bad-ballot")))
        }
    }

    /// Closes the vote if it's complete, or records it and announces whose turn it is.
    fn after_ballot(&mut self, open: OpenVote, rng: &mut DetRng) {
        let complete = match self.settings.order {
            Order::Round => open.turn >= open.voters.len(),
            Order::Together => !self.settings.change_votes && open.everyone_voted(),
        };
        if complete {
            self.close(&open, rng);
            return;
        }
        self.truth(Subject::Game, OPEN, open.to_value());
        if self.settings.order == Order::Round
            && let Some(next) = open.voters.get(open.turn)
        {
            self.publish(VOTE_TURN, map([(SEAT, Value::Seat(*next))]));
        }
        self.day.open = Some(open);
    }

    /// How much each ballot counts: what abilities say, or the seat's [`VOTE_WEIGHT`] fact, or 1.
    pub(super) fn weights(&self, seats: &[SeatId]) -> BTreeMap<SeatId, i64> {
        let state = self.now();
        let asked = self.ask(&VOTE_WEIGHT.0, seats);
        seats
            .iter()
            .map(|seat| {
                let fact = seat_fact(&state, *seat, &VOTE_WEIGHT).as_int();
                let asked = asked.get(seat).copied().flatten();
                (*seat, asked.or(fact).unwrap_or(1))
            })
            .collect()
    }
}
