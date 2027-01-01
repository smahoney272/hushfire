//! Closing a vote: counting it, and who leads.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::layers::Subject;
use hushfire_engine::rng::DetRng;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::data::{int, map, seats};
use crate::day::shown_living;

use super::settings::{Ballots, Needed, Resolve};
use super::state::OpenVote;
use super::tally::{Picked, passes, pick};
use super::{
    BALLOTS_KEY, Ballot, CHOICE, DONE, LEADER_VOTES, LEADERS, LEADING, NO_KEY, NOMINEE, OPEN,
    PASSED, Run, SEAT, SEATS, SKIP, SPENT_IN_SECRET, TIED, TOTALS, VOTE_BALLOT, VOTE_CLOSED,
    VOTE_KEY, VOTES, YES_KEY, count, open_ballots,
};

impl Run<'_> {
    pub(super) fn close(&mut self, open: &OpenVote, rng: &mut DetRng) {
        if open.exile {
            self.close_exile(open, rng);
            return;
        }
        let mut open = open.clone();
        self.cast_required(&mut open, rng);
        let open = &open;
        if self.day.done {
            // An ability executed someone, which ends the vote uncounted.
            self.discard(open);
            return;
        }
        // Count before the ballots are cleared, so abilities can read them.
        let voted: Vec<SeatId> = open.ballots.keys().copied().collect();
        let weights = self.weights(&voted);
        let mut sums: BTreeMap<Ballot, i64> = BTreeMap::new();
        for (seat, ballot) in &open.ballots {
            let sum = sums.entry(*ballot).or_default();
            *sum = sum.saturating_add(weights.get(seat).copied().unwrap_or(1));
        }
        // A total can't fall below nothing, whatever counts against it.
        let totals: BTreeMap<Ballot, u64> = sums
            .into_iter()
            .map(|(ballot, sum)| (ballot, u64::try_from(sum).unwrap_or(0)))
            .collect();
        let ballots = open
            .ballots
            .iter()
            .map(|(s, b)| map([(SEAT, Value::Seat(*s)), (VOTE_KEY, b.to_value())]))
            .collect();
        let living = u64::try_from(shown_living(&self.now()).count()).unwrap_or(u64::MAX);

        if let Some(nominee) = open.nominee {
            self.close_nomination(open, nominee, &totals, living, ballots, rng);
        } else {
            self.clear(open);
            let mut data = Vec::new();
            if self.day.ballots != Ballots::Secret {
                data.push((BALLOTS_KEY, Value::List(ballots)));
            }
            let needed = open.needed.unwrap_or(self.settings.needed);
            self.close_choice(open, &totals, needed, living, data, rng);
        }
    }

    /// Clears the ballots and counts down dead players' votes.
    pub(super) fn clear(&mut self, open: &OpenVote) {
        for (seat, ballot) in &open.ballots {
            self.truth(Subject::Seat(*seat), VOTE_BALLOT, Value::Unit);
            if self.uses_a_vote(*seat, *ballot) {
                self.use_a_vote(*seat);
                if self.day.ballots == Ballots::Secret {
                    self.truth(Subject::Seat(*seat), SPENT_IN_SECRET, Value::Bool(true));
                }
            }
        }
        self.truth(Subject::Game, OPEN, Value::Unit);
    }

    /// Counts a vote on a nominee. Intercepts may change the result before it's announced, seeing
    /// every ballot even when ballots are secret.
    fn close_nomination(
        &mut self,
        open: &OpenVote,
        nominee: SeatId,
        totals: &BTreeMap<Ballot, u64>,
        living: u64,
        ballots: Vec<Value>,
        rng: &mut DetRng,
    ) {
        let yes = totals.get(&Ballot::Yes).copied().unwrap_or(0);
        let no = totals.get(&Ballot::No).copied().unwrap_or(0);
        let needed = open.needed.unwrap_or(self.settings.needed);
        let passed = passes(needed, yes, no, living);
        let result = map([
            (BALLOTS_KEY, Value::List(ballots)),
            (NOMINEE, Value::Seat(nominee)),
            (YES_KEY, int(yes)),
            (NO_KEY, int(no)),
            (PASSED, Value::Bool(passed)),
        ]);
        let changed = self.with_table(&[], |table| {
            Some(table.intercept(VOTE_CLOSED, result.clone(), rng))
        });
        let (result, done) = changed.unwrap_or((Some(result.clone()), Vec::new()));
        let mut result = match result {
            Some(Value::Map(result)) => result,
            // Cancelled: the vote fails.
            _ => BTreeMap::from([
                (NOMINEE, Value::Seat(nominee)),
                (YES_KEY, int(yes)),
                (NO_KEY, int(no)),
                (PASSED, Value::Bool(false)),
            ]),
        };
        self.clear(open);
        self.take_in(done, rng);
        let passed = result.get(&PASSED).and_then(Value::as_bool) == Some(true);
        let yes = count(result.get(&YES_KEY).unwrap_or(&Value::Unit));
        if self.day.ballots == Ballots::Secret {
            result.remove(&BALLOTS_KEY);
        } else {
            result.insert(BALLOTS_KEY, open_ballots(open));
        }
        result.insert(NOMINEE, Value::Seat(nominee));
        self.raise(VOTE_CLOSED, Value::Map(result), Visibility::Public, rng);
        if passed && !self.day.done {
            match self.settings.resolve {
                Resolve::AtOnce => self.execute(nominee, rng),
                Resolve::EndOfDay => self.lead(nominee, yes),
            }
        }
    }

    fn close_choice(
        &mut self,
        open: &OpenVote,
        totals: &BTreeMap<Ballot, u64>,
        needed: Needed,
        living: u64,
        mut data: Vec<(Name, Value)>,
        rng: &mut DetRng,
    ) {
        let by_choice: BTreeMap<Option<SeatId>, u64> = totals
            .iter()
            .filter_map(|(b, n)| match b {
                Ballot::For(seat) => Some((Some(*seat), *n)),
                Ballot::Skip => Some((None, *n)),
                Ballot::Yes | Ballot::No => None,
            })
            .collect();
        let list = by_choice
            .iter()
            .map(|(c, n)| {
                let choice = c.map_or(Value::Name(SKIP), Value::Seat);
                map([(CHOICE, choice), (VOTES, int(*n))])
            })
            .collect();
        data.push((TOTALS, Value::List(list)));
        self.raise(VOTE_CLOSED, map(data), Visibility::Public, rng);
        if self.day.done {
            return;
        }
        match pick(&by_choice, needed, living) {
            Picked::One(seat) => self.execute(seat, rng),
            Picked::Nobody => self.no_execution(rng),
            // Still level after a second vote.
            Picked::Tied(_) if open.among.is_some() => self.no_execution(rng),
            Picked::Tied(tied) => self.settle_tie(&tied, rng),
        }
    }

    /// A passed nominee becomes the day's leader if they have the most votes, or ties.
    fn lead(&mut self, nominee: SeatId, yes: u64) {
        match yes.cmp(&self.day.leader_votes) {
            Ordering::Greater => {
                self.day.leaders = vec![nominee];
                self.day.leader_votes = yes;
            }
            // Nominated again with as many votes as before, they still lead alone.
            Ordering::Equal if self.day.leaders.contains(&nominee) => return,
            Ordering::Equal => self.day.leaders.push(nominee),
            Ordering::Less => return,
        }
        let leaders = seats(&self.day.leaders);
        self.truth(Subject::Game, LEADERS, leaders.clone());
        self.truth(Subject::Game, LEADER_VOTES, int(self.day.leader_votes));
        self.publish(
            LEADING,
            map([(SEATS, leaders), (VOTES, int(self.day.leader_votes))]),
        );
    }

    pub(super) fn resolve(&mut self, rng: &mut DetRng) {
        if self.day.tied.is_some() {
            // Ended without the Narrator's pick.
            self.no_execution(rng);
            return;
        }
        let leaders: Vec<Option<SeatId>> = self.day.leaders.iter().copied().map(Some).collect();
        match leaders.as_slice() {
            [] => self.no_execution(rng),
            [Some(seat)] => self.execute(*seat, rng),
            _ => self.settle_tie(&leaders, rng),
        }
    }

    pub(super) fn finish(&mut self) {
        self.day.done = true;
        self.truth(Subject::Game, DONE, Value::Bool(true));
        if self.day.tied.take().is_some() {
            self.truth(Subject::Game, TIED, Value::Unit);
        }
        self.drop_waiting();
    }
}
