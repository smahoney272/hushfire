//! Settling a tie for the most votes: nobody, one at random, a second vote, or the Narrator's pick.

use hushfire_engine::id::SeatId;
use hushfire_engine::input::Actor;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::rng::DetRng;
use hushfire_engine::value::Value;

use crate::data::{map, seats, set_timer};
use crate::day::shown_alive;

use super::settings::{Needed, Ties};
use super::state::OpenVote;
use super::{Ballot, Run, SEATS, TIED, VOTE, VOTE_TIED, VOTE_TIMER};

impl Run<'_> {
    /// Settles a tie between these choices, as the settings say. `None` is a vote for nobody.
    pub(super) fn settle_tie(&mut self, tied: &[Option<SeatId>], rng: &mut DetRng) {
        match self.settings.ties {
            Ties::NoOne => self.no_execution(rng),
            Ties::Random => match rng.choose(tied) {
                Some(Some(seat)) => self.execute(*seat, rng),
                Some(None) | None => self.no_execution(rng),
            },
            Ties::Runoff => {
                let among = self.still_alive(tied);
                if among.is_empty() {
                    self.no_execution(rng);
                } else {
                    self.runoff(among, rng);
                }
            }
            Ties::Narrator => {
                let among = self.still_alive(tied);
                if among.is_empty() {
                    self.no_execution(rng);
                } else {
                    self.truth(Subject::Game, TIED, seats(&among));
                    self.publish(VOTE_TIED, map([(SEATS, seats(&among))]));
                    self.day.tied = Some(among);
                }
            }
        }
    }

    /// The tied players who can still be put out.
    fn still_alive(&self, tied: &[Option<SeatId>]) -> Vec<SeatId> {
        let state = self.now();
        let players = tied.iter().flatten().copied();
        players.filter(|seat| shown_alive(&state, *seat)).collect()
    }

    /// Opens a second vote between the tied, which the most votes wins.
    fn runoff(&mut self, among: Vec<SeatId>, rng: &mut DetRng) {
        let needed = Some(Needed::Plurality).filter(|n| *n != self.settings.needed);
        let open = OpenVote {
            needed,
            among: Some(among),
            ..self.new_vote(None, None)
        };
        // The first vote's timer may still be running.
        if let Some(seconds) = self.settings.seconds {
            self.events.push(set_timer(VOTE, VOTE_TIMER, seconds));
        }
        self.begin(open, rng);
    }

    /// The Narrator picks one of the tied, or nobody.
    pub(super) fn break_tie(
        &mut self,
        actor: &Actor,
        args: &Value,
        rng: &mut DetRng,
    ) -> Result<(), Refusal> {
        if *actor != Actor::Facilitator {
            return Err(Refusal(name!("not-allowed")));
        }
        self.no_open_vote()?;
        let tied = self.day.tied.clone().ok_or(Refusal(name!("no-tie")))?;
        match Ballot::from_value(args) {
            Some(Ballot::Skip) => self.no_execution(rng),
            Some(Ballot::For(seat)) if tied.contains(&seat) && shown_alive(self.state, seat) => {
                self.execute(seat, rng);
            }
            _ => return Err(Refusal(name!("bad-target"))),
        }
        Ok(())
    }
}
