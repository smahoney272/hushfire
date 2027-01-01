//! How votes look on screens.
//!
//! Everything players see is rebuilt from the vote's published events. Totals while a vote is open
//! count public ballots as one each, because a seat's true weight is hidden until the vote closes.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::language::rules::Capability;
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::screen::describe::{self, NarratorParts, TableParts, of_module};
use hushfire_engine::screen::prompt::{Answer, Args, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::screen::view::{self, Leading, Pick, Total};
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;

use super::private::Sent;
use super::settings::{
    DeadAbilities, DeadVotes, Kind, Needed, Nominations, Order, Outcome, VoteSettings,
};
use super::{
    AMONG, BALLOT_CAST, BALLOT_RECORDED, BALLOTS_KEY, BALLOTS_TODAY, BY, Ballot, CHOICE, CHOSEN,
    EXECUTED, EXILE_CALLED, EXILE_CLOSED, LEADING, NEEDED, NO_EXECUTION, NO_KEY, NOMINATION_SENT,
    NOMINATIONS_ALLOWED, NOMINATIONS_KEY, NOMINEE, NONE_CHOSEN, OWN_VOTES_LEFT, PASSED, SEAT,
    SEATS, SKIP, SPENDS, SUPPORT, SUPPORT_GIVEN, SUPPORTERS, TOTALS, VOTE, VOTE_CLOSED, VOTE_KEY,
    VOTE_OPENED, VOTE_REQUIRED, VOTE_TIED, VOTE_TURN, VOTED, VOTERS, VOTES, VOTES_LEFT_TOLD,
    VOTING_RESUMED, YES_KEY,
};
use crate::data::read_seats;
use crate::day::{ALIVE, shown_living};
use crate::setup::{is_traveller, travellers};
use crate::states::Withheld;

/// A vote as a viewer's events tell it.
#[derive(Debug, Clone, Default)]
struct Seen {
    nominee: Option<SeatId>,
    by: Option<SeatId>,
    voters: Vec<SeatId>,
    turn: Option<SeatId>,
    /// Who voted, and how if the viewer saw that in public.
    ballots: BTreeMap<SeatId, Option<Pick>>,
    /// The viewer's own ballot, when ballots aren't public.
    own: Option<Ballot>,
    /// The final totals, once it's closed.
    totals: Option<Vec<Total>>,
    /// Whether it's an exile: its voters are those who may support it.
    exile: bool,
    /// What it takes to pass, when abilities said other than the settings.
    needed: Option<Needed>,
    /// In a runoff, the tied players it's between.
    among: Option<Vec<SeatId>>,
    /// Whether the viewer must cast a ballot that counts.
    must: bool,
}

/// The current phase's voting as a viewer's events tell it.
#[derive(Debug, Clone, Default)]
struct Day {
    /// Every vote so far this phase, oldest first. Only the last can be open.
    votes: Vec<Seen>,
    leading: Option<Leading>,
    /// The tied players the Narrator is choosing between.
    tied: Option<Vec<SeatId>>,
    over: bool,
    /// Once the day's voting has resumed after its execution, the seats that may still nominate.
    resumed: Option<Vec<SeatId>>,
}

impl Day {
    fn read(events: &[PlayerEvent]) -> Self {
        let mut day = Self::default();
        for (name, data) in of_module(events, &VOTE) {
            if *name == VOTE_OPENED {
                day.votes.push(Seen {
                    nominee: data.get(&NOMINEE).and_then(Value::as_seat),
                    by: data.get(&BY).and_then(Value::as_seat),
                    voters: read_seats(data.get(&VOTERS)),
                    needed: data.get(&NEEDED).and_then(Needed::read),
                    among: data.get(&AMONG).map(|among| read_seats(Some(among))),
                    ..Seen::default()
                });
            } else if *name == EXILE_CALLED {
                day.votes.push(Seen {
                    nominee: data.get(&NOMINEE).and_then(Value::as_seat),
                    by: data.get(&BY).and_then(Value::as_seat),
                    voters: read_seats(data.get(&SUPPORTERS)),
                    exile: true,
                    ..Seen::default()
                });
            } else if *name == LEADING {
                day.leading = Some(Leading {
                    seats: read_seats(data.get(&SEATS)),
                    votes: number(data.get(&VOTES)),
                });
            } else if *name == VOTE_TIED {
                day.tied = Some(read_seats(data.get(&SEATS)));
            } else if [EXECUTED, NO_EXECUTION, CHOSEN, NONE_CHOSEN].contains(name) {
                day.over = true;
            } else if *name == VOTING_RESUMED {
                // Counted afresh, for these seats' nominations alone.
                day.over = false;
                day.leading = None;
                day.tied = None;
                day.resumed = Some(read_seats(data.get(&SEATS)));
            } else if let Some(vote) = day.votes.last_mut() {
                vote.follow(name, data);
            }
        }
        day
    }

    fn open(&self) -> Option<&Seen> {
        self.votes.last().filter(|v| v.totals.is_none())
    }
}

impl Seen {
    fn follow(&mut self, name: &Name, data: &Value) {
        let seat = data.get(&SEAT).and_then(Value::as_seat);
        if *name == SUPPORT_GIVEN {
            let yes = data.get(&SUPPORT).and_then(Value::as_bool);
            if let (Some(seat), Some(yes)) = (seat, yes) {
                self.ballots
                    .insert(seat, Some(if yes { Pick::Yes } else { Pick::No }));
            }
            return;
        }
        if *name == EXILE_CLOSED {
            let no = self
                .ballots
                .values()
                .filter(|p| **p == Some(Pick::No))
                .count();
            self.totals = Some(vec![
                Total {
                    pick: Pick::Yes,
                    votes: number(data.get(&SUPPORT)),
                },
                Total {
                    pick: Pick::No,
                    votes: u32::try_from(no).unwrap_or(u32::MAX),
                },
            ]);
            return;
        }
        let ballot = data.get(&VOTE_KEY).and_then(Ballot::from_value);
        if *name == VOTE_TURN {
            self.turn = seat;
        } else if *name == BALLOT_CAST || *name == VOTED {
            if let Some(seat) = seat {
                self.ballots.insert(seat, ballot.map(pick));
            }
        } else if *name == VOTE_REQUIRED {
            self.must = true;
        } else if *name == BALLOT_RECORDED {
            self.own = ballot;
        } else if *name == VOTE_CLOSED {
            self.turn = None;
            for entry in data
                .get(&BALLOTS_KEY)
                .and_then(Value::as_list)
                .unwrap_or_default()
            {
                if let Some(seat) = entry.get(&SEAT).and_then(Value::as_seat) {
                    let ballot = entry.get(&VOTE_KEY).and_then(Ballot::from_value);
                    self.ballots.insert(seat, ballot.map(pick));
                }
            }
            self.totals = Some(closing_totals(data));
        }
    }

    /// How `seat` voted, as that seat knows it.
    fn ballot_of(&self, seat: SeatId) -> Option<Pick> {
        self.own
            .map(pick)
            .or_else(|| self.ballots.get(&seat).copied().flatten())
    }

    fn show(&self, settings: &VoteSettings, alive: usize) -> view::Vote {
        let (rule, needed) = match self.needed.unwrap_or(settings.needed) {
            // Half of everyone who may support it, the dead too.
            _ if self.exile => (name!("exile"), Some(self.voters.len().div_ceil(2))),
            Needed::Plurality => (name!("plurality"), None),
            Needed::MoreThanHalf => (name!("more-than-half"), Some(alive / 2 + 1)),
            Needed::AtLeastHalf => (name!("at-least-half"), Some(alive.div_ceil(2))),
            Needed::AtLeast(n) => (name!("at-least"), usize::try_from(n).ok()),
        };
        view::Vote {
            nominee: self.nominee,
            by: self.by,
            voters: self.voters.clone(),
            turn: self.turn,
            ballots: self
                .ballots
                .iter()
                .map(|(seat, pick)| view::Ballot {
                    seat: *seat,
                    pick: *pick,
                })
                .collect(),
            totals: self.totals.clone().unwrap_or_else(|| self.running_totals()),
            rule,
            needed: needed.and_then(|n| u32::try_from(n).ok()),
            open: self.totals.is_none(),
        }
    }

    fn running_totals(&self) -> Vec<Total> {
        let mut totals: BTreeMap<Pick, u32> = BTreeMap::new();
        for pick in self.ballots.values().flatten() {
            let votes = totals.entry(*pick).or_default();
            *votes = votes.saturating_add(1);
        }
        totals
            .into_iter()
            .map(|(pick, votes)| Total { pick, votes })
            .collect()
    }
}

fn closing_totals(data: &Value) -> Vec<Total> {
    if data.get(&YES_KEY).is_some() {
        return vec![
            Total {
                pick: Pick::Yes,
                votes: number(data.get(&YES_KEY)),
            },
            Total {
                pick: Pick::No,
                votes: number(data.get(&NO_KEY)),
            },
        ];
    }
    data.get(&TOTALS)
        .and_then(Value::as_list)
        .unwrap_or_default()
        .iter()
        .filter_map(|total| {
            Some(Total {
                pick: pick(Ballot::from_value(total.get(&CHOICE)?)?),
                votes: number(total.get(&VOTES)),
            })
        })
        .collect()
}

/// The vote in progress, who leads, and dead players' remaining votes.
pub(super) fn table(view: &PublicView, settings: &VoteSettings) -> TableParts {
    let day = Day::read(view.this_phase());
    TableParts {
        vote: day
            .votes
            .last()
            .map(|v| v.show(settings, view.alive().len())),
        leading: day.leading.clone(),
        badges: badges(view, settings),
        ..TableParts::default()
    }
}

/// How many votes each dead seat has left. Secret ballots don't say whether a vote was spent, so
/// from the first day with them there are no badges.
fn badges(view: &PublicView, settings: &VoteSettings) -> Vec<(SeatId, Text)> {
    if any_secret(&view.events, settings) {
        return Vec::new();
    }
    let mut dead = BTreeSet::new();
    let mut left: BTreeMap<SeatId, Option<u32>> = BTreeMap::new();
    let at_death = settings.dead_votes.at_death();
    let at_death = at_death.map(|n| u32::try_from(n).unwrap_or(u32::MAX));
    for event in &view.events {
        match event {
            PlayerEvent::Announced {
                about: Subject::Seat(seat),
                fact,
                value,
            } if *fact == ALIVE => {
                if *value == Value::Bool(false) {
                    dead.insert(*seat);
                } else {
                    dead.remove(seat);
                }
            }
            PlayerEvent::Module { module, name, data } if *module == VOTE => {
                if *name == VOTES_LEFT_TOLD
                    && let Some(seat) = data.get(&SEAT).and_then(Value::as_seat)
                {
                    left.insert(seat, Some(number(data.get(&VOTES))));
                } else if *name == VOTE_CLOSED {
                    for seat in spenders(data).filter(|s| dead.contains(s)) {
                        let left = left.entry(seat).or_insert(at_death);
                        *left = left.map(|n| n.saturating_sub(1));
                    }
                }
            }
            _ => {}
        }
    }
    dead.into_iter()
        .filter_map(|seat| Some((seat, left.get(&seat).copied().unwrap_or(at_death)?)))
        .filter(|(_, votes)| *votes > 0)
        .map(|(seat, votes)| {
            let text = Text::new("votes-left").with(VOTES, &Value::Int(i64::from(votes)));
            (seat, text)
        })
        .collect()
}

/// Who cast a ballot that spends a dead player's vote, as a closed vote showed it.
fn spenders(closed: &Value) -> impl Iterator<Item = SeatId> {
    let ballots = closed.get(&BALLOTS_KEY).and_then(Value::as_list);
    ballots.unwrap_or_default().iter().filter_map(|entry| {
        let ballot = Ballot::from_value(entry.get(&VOTE_KEY)?)?;
        entry.get(&SEAT)?.as_seat().filter(|_| ballot.spends())
    })
}

/// A player's ballot, or their nomination.
pub(super) fn prompts(view: &SeatView, settings: &VoteSettings, withheld: &Withheld) -> Vec<Offer> {
    let day = Day::read(view.this_phase());
    if day.over {
        return Vec::new();
    }
    let count = opened(&view.events);
    match day.open() {
        Some(vote) if vote.exile => support_prompt(view, vote, count).into_iter().collect(),
        Some(vote) => ballot_prompt(view, settings, vote, count)
            .into_iter()
            .collect(),
        None => nomination(view, settings, &day, count, withheld)
            .into_iter()
            .chain(exile_offer(
                callable(view),
                settings,
                &day,
                (view.phases_entered(), count),
                false,
            ))
            .collect(),
    }
}

/// Asks a seat whether it supports the exile being called, until it answers.
fn support_prompt(view: &SeatView, exile: &Seen, count: usize) -> Option<Offer> {
    let nominee = exile.nominee?;
    if !exile.voters.contains(&view.seat) || exile.ballots.contains_key(&view.seat) {
        return None;
    }
    let wording = Text::new("support-exile").with(NOMINEE, &Value::Seat(nominee));
    let prompt = Prompt::asked(
        format!("support-{count}"),
        name!("support"),
        PromptKind::YesNo,
        wording,
    );
    let reply = Reply::new(name!("support"), Args::Answer).for_seat(SEAT, Some(SUPPORT));
    Some(Offer { prompt, reply })
}

/// The living travellers a seat could call for exile: those whose drop-in roles the table was told.
fn callable(view: &SeatView) -> Vec<SeatId> {
    let announced = view.events.iter().filter_map(|event| match event {
        PlayerEvent::Announced { about, fact, value } => Some((*about, fact, value)),
        _ => None,
    });
    let travellers = travellers(announced);
    view.alive()
        .into_iter()
        .filter(|s| travellers.contains(s))
        .collect()
}

/// Offers to call for the exile of a living traveller not yet called for today. Any seat may,
/// living or dead, and the Narrator. `at` is the phases entered and the votes opened so far.
fn exile_offer(
    alive: Vec<SeatId>,
    settings: &VoteSettings,
    day: &Day,
    (phase, count): (usize, usize),
    narrator: bool,
) -> Option<Offer> {
    if !settings.exile {
        return None;
    }
    let called: BTreeSet<SeatId> = day
        .votes
        .iter()
        .filter(|v| v.exile)
        .filter_map(|v| v.nominee)
        .collect();
    let choices: Vec<SeatId> = alive.into_iter().filter(|s| !called.contains(s)).collect();
    if choices.is_empty() {
        return None;
    }
    let reply = if narrator {
        Reply::new(name!("exile"), Args::Under(NOMINEE, BTreeMap::new()))
    } else {
        Reply::new(name!("exile"), Args::Answer).for_seat(BY, Some(NOMINEE))
    };
    Some(Offer {
        prompt: Prompt::offered(
            format!("exile-{phase}-{count}"),
            name!("exile"),
            PromptKind::one_seat(choices),
            Text::new("call-exile"),
        ),
        reply,
    })
}

fn ballot_prompt(
    view: &SeatView,
    settings: &VoteSettings,
    vote: &Seen,
    count: usize,
) -> Option<Offer> {
    let voted = vote.ballots.contains_key(&view.seat);
    let waiting_for_turn = settings.order == Order::Round && vote.turn != Some(view.seat);
    if !vote.voters.contains(&view.seat) || (voted && !settings.change_votes) || waiting_for_turn {
        return None;
    }
    if own_dead_vote_spent(view, settings) {
        // Only a ballot that doesn't count is open to them, so offer just that, and only until
        // it's cast: changing it would change nothing.
        if voted {
            return None;
        }
        let ballot = match vote.nominee {
            Some(_) => Ballot::No,
            None => Ballot::Skip,
        };
        let prompt = Prompt::asked(
            format!("vote-{count}"),
            name!("vote"),
            PromptKind::Acknowledge,
            Text::new("vote-spent"),
        );
        let reply = Reply::new(name!("vote"), Args::Fixed(ballot.to_value()))
            .for_seat(SEAT, Some(VOTE_KEY));
        return Some(Offer { prompt, reply });
    }
    if vote.must
        && let Some(nominee) = vote.nominee
    {
        // There's one thing they can cast, and changing it would change nothing.
        let wording = Text::new("vote-must").with(NOMINEE, &Value::Seat(nominee));
        let prompt = Prompt::asked(
            format!("vote-{count}"),
            name!("vote"),
            PromptKind::Acknowledge,
            wording,
        );
        let reply = Reply::new(name!("vote"), Args::Fixed(Ballot::Yes.to_value()))
            .for_seat(SEAT, Some(VOTE_KEY));
        return (!voted).then_some(Offer { prompt, reply });
    }
    // A vote that only announces its result chooses someone, rather than voting them out.
    let (on_nominee, for_someone, again) = match settings.outcome {
        Outcome::Execute => ("vote-on-nominee", "vote-for-someone", "vote-again"),
        Outcome::Announce => ("choose-nominee", "choose-someone", "choose-again"),
    };
    let alive = view.alive();
    let (kind, wording, skip) = match vote.nominee {
        Some(nominee) => (
            PromptKind::YesNo,
            Text::new(on_nominee).with(NOMINEE, &Value::Seat(nominee)),
            "vote-abstain",
        ),
        None => (
            PromptKind::one_seat(match &vote.among {
                Some(tied) => alive.into_iter().filter(|s| tied.contains(s)).collect(),
                None => alive,
            }),
            Text::new(if vote.among.is_some() {
                again
            } else {
                for_someone
            }),
            "vote-for-nobody",
        ),
    };
    let mut prompt = Prompt::asked(format!("vote-{count}"), name!("vote"), kind, wording);
    prompt.can_change = settings.change_votes;
    prompt.current = vote.ballot_of(view.seat).map(answer);
    let mut reply = Reply::new(name!("vote"), Args::Answer).for_seat(SEAT, Some(VOTE_KEY));
    if settings.skip && !vote.must {
        prompt.pass = Some(Text::new(skip));
        reply = reply.passing(name!("vote"), Value::Name(SKIP));
    }
    Some(Offer { prompt, reply })
}

/// Whether ballots have been secret on any day so far: by the settings, or today's ballots.
fn any_secret(events: &[PlayerEvent], settings: &VoteSettings) -> bool {
    let secret = Value::Name(super::Ballots::Secret.name());
    settings.ballots == super::Ballots::Secret
        || of_module(events, &VOTE)
            .any(|(name, data)| *name == BALLOTS_TODAY && data.get(&BALLOTS_KEY) == Some(&secret))
}

/// Whether this seat is dead and has no votes left. Only secret ballots keep such a seat among the
/// voters, and then only what it was told says so: its own recorded ballots, each saying whether it
/// spends a vote, which one that abilities grant never does, and what abilities changed.
fn own_dead_vote_spent(view: &SeatView, settings: &VoteSettings) -> bool {
    if !any_secret(&view.events, settings) {
        return false;
    }
    let mut dead = false;
    let mut spends = false;
    // With no votes from the settings, a seat votes only by what it's told it has.
    let mut left = (settings.dead_votes == DeadVotes::Once).then_some(1);
    for event in &view.events {
        match event {
            PlayerEvent::Announced {
                about: Subject::Seat(seat),
                fact,
                value,
            } if *seat == view.seat && *fact == ALIVE => {
                dead = *value == Value::Bool(false);
            }
            PlayerEvent::Module { module, name, data } if *module == VOTE => {
                if *name == VOTE_OPENED {
                    spends = false;
                } else if *name == BALLOT_RECORDED {
                    spends = dead && data.get(&SPENDS) == Some(&Value::Bool(true));
                } else if *name == VOTE_CLOSED && spends {
                    left = left.map(|n: u32| n.saturating_sub(1));
                } else if (*name == OWN_VOTES_LEFT || *name == VOTES_LEFT_TOLD)
                    && data.get(&SEAT) == Some(&Value::Seat(view.seat))
                {
                    left = Some(number(data.get(&VOTES)));
                }
            }
            _ => {}
        }
    }
    dead && left == Some(0)
}

fn nomination(
    view: &SeatView,
    settings: &VoteSettings,
    day: &Day,
    count: usize,
    withheld: &Withheld,
) -> Option<Offer> {
    // Private nominations don't say who made them, so the seat goes by what it was told.
    let private = settings.nominations == Nominations::Private;
    let sent: Vec<SeatId> = of_module(view.this_phase(), &VOTE)
        .filter(|(name, _)| **name == NOMINATION_SENT)
        .filter_map(|(_, data)| data.get(&NOMINEE)?.as_seat())
        .collect();
    let nominated = day
        .votes
        .iter()
        .filter(|v| !v.exile && v.by == Some(view.seat));
    let made = if private {
        sent.len()
    } else {
        nominated.count()
    };
    if day
        .resumed
        .as_ref()
        .is_some_and(|may| !may.contains(&view.seat))
    {
        return None;
    }
    let alive = view.alive();
    // Abilities may have let this seat nominate more or less often than the settings say.
    let me = Value::Seat(view.seat);
    let told = of_module(view.this_phase(), &VOTE)
        .filter(|(name, data)| **name == NOMINATIONS_ALLOWED && data.get(&SEAT) == Some(&me))
        .map(|(_, data)| number(data.get(&NOMINATIONS_KEY)))
        .next_back();
    let allowed = told.unwrap_or(settings.nominations_per_seat);
    // A dead seat nominates only by its abilities, and is told so.
    let may = alive.contains(&view.seat)
        || settings.dead_abilities == DeadAbilities::Count && told.is_some();
    let may = may && withheld.leaves(view.seat, Capability::Nominate);
    if settings.kind != Kind::Nominate || day.tied.is_some() || !may || !fewer(made, allowed) {
        return None;
    }
    let mut choices = nominees(alive, settings, day, withheld);
    if day.resumed.is_none() {
        choices.retain(|s| !sent.contains(s));
    }
    if choices.is_empty() {
        return None;
    }
    let (id, wording) = if private {
        let id = format!("nominate-{}-{count}-{made}", view.phases_entered());
        (id, "nominate-in-private")
    } else {
        let id = format!("nominate-{}-{count}", view.phases_entered());
        (id, "nominate-someone")
    };
    Some(Offer {
        prompt: Prompt::offered(
            id,
            name!("nominate"),
            PromptKind::one_seat(choices),
            Text::new(wording),
        ),
        reply: Reply::new(name!("nominate"), Args::Answer).for_seat(BY, Some(NOMINEE)),
    })
}

/// The seats that can still be nominated this phase.
fn nominees(
    alive: Vec<SeatId>,
    settings: &VoteSettings,
    day: &Day,
    withheld: &Withheld,
) -> Vec<SeatId> {
    alive
        .into_iter()
        .filter(|seat| withheld.leaves(*seat, Capability::BeNominated))
        .filter(|seat| {
            let times = day
                .votes
                .iter()
                .filter(|v| !v.exile && v.nominee == Some(*seat))
                .count();
            fewer(times, settings.nominations_per_nominee)
        })
        .collect()
}

/// What a host can do: close the vote that's open, or end the day's voting.
pub(super) fn host(view: &PublicView, settings: &VoteSettings) -> Vec<Offer> {
    let day = Day::read(view.this_phase());
    if day.over || day.tied.is_some() {
        return Vec::new();
    }
    if let Some(open) = day.open() {
        return vec![close(open, opened(&view.events))];
    }
    if settings.kind != Kind::Nominate {
        return Vec::new();
    }
    // Whether anyone has nominated in private isn't theirs to know.
    vec![end(view.phases_entered(), false)]
}

/// Closes the vote that's open. `count` is how many have been opened.
fn close(open: &Seen, count: usize) -> Offer {
    let wording = if open.exile {
        "close-exile"
    } else {
        "close-vote"
    };
    Offer {
        prompt: Prompt::offered(
            format!("close-vote-{count}"),
            name!("close-vote"),
            PromptKind::Acknowledge,
            Text::new(wording),
        ),
        reply: Reply::new(name!("close"), Args::Fixed(Value::Unit)),
    }
}

/// Ends the day's voting, or its nominations if some were `sent` in private and are still to be voted on.
fn end(phase: usize, sent: bool) -> Offer {
    Offer {
        prompt: Prompt::offered(
            format!("end-voting-{phase}"),
            name!("end-voting"),
            PromptKind::Acknowledge,
            Text::new(if sent {
                "end-nominations"
            } else {
                "end-voting"
            }),
        ),
        reply: Reply::new(name!("resolve"), Args::Fixed(Value::Unit)),
    }
}

/// Running the vote: closing it, or nominating, executing and ending the day's voting.
pub(super) fn narrator(
    state: &GameState,
    view: &PublicView,
    settings: &VoteSettings,
    withheld: &Withheld,
) -> NarratorParts {
    let day = Day::read(view.this_phase());
    if day.over {
        return NarratorParts::default();
    }
    let count = opened(&view.events);
    let phase = view.phases_entered();
    let mut offers = Vec::new();
    if let Some(open) = day.open() {
        offers.push(close(open, count));
    } else if let Some(tied) = &day.tied {
        offers.push(tie_break(state, settings, tied, (phase, count)));
    } else {
        let alive: Vec<SeatId> = shown_living(state).collect();
        if settings.kind == Kind::Nominate {
            let choices = nominees(alive.clone(), settings, &day, withheld);
            if !choices.is_empty() {
                offers.push(Offer {
                    prompt: Prompt::offered(
                        format!("nominate-{phase}-{count}"),
                        name!("nominate"),
                        PromptKind::one_seat(choices),
                        Text::new("nominate-someone"),
                    ),
                    reply: Reply::new(name!("nominate"), Args::Under(NOMINEE, BTreeMap::new())),
                });
            }
            offers.push(end(phase, !Sent::read(state).is_empty()));
        }
        offers.push(Offer {
            prompt: Prompt::offered(
                format!("execute-{phase}"),
                name!("execute"),
                PromptKind::one_seat(alive),
                Text::new(match settings.outcome {
                    Outcome::Execute => "execute-someone",
                    Outcome::Announce => "choose-without-a-vote",
                }),
            ),
            reply: Reply::new(name!("execute"), Args::Answer),
        });
    }
    if day.open().is_none() {
        let callable: Vec<SeatId> = shown_living(state)
            .filter(|s| is_traveller(state, *s))
            .collect();
        offers.extend(exile_offer(callable, settings, &day, (phase, count), true));
    }
    NarratorParts {
        offers,
        ..NarratorParts::default()
    }
}

/// Asks the Narrator to pick one of the tied, or nobody. `at` is as in [`exile_offer`].
fn tie_break(
    state: &GameState,
    settings: &VoteSettings,
    tied: &[SeatId],
    (phase, count): (usize, usize),
) -> Offer {
    let choices = shown_living(state).filter(|s| tied.contains(s)).collect();
    let mut prompt = Prompt::asked(
        format!("break-tie-{phase}-{count}"),
        name!("break-tie"),
        PromptKind::one_seat(choices),
        Text::new(match settings.outcome {
            Outcome::Execute => "break-tie",
            Outcome::Announce => "break-tie-choosing",
        }),
    );
    prompt.pass = Some(Text::new("vote-for-nobody"));
    let reply = Reply::new(name!("break-tie"), Args::Answer);
    let reply = reply.passing(name!("break-tie"), Value::Name(SKIP));
    Offer { prompt, reply }
}

/// The story log's wording for the vote's events.
pub(super) fn story(name: &Name, data: &Value) -> Option<Text> {
    if *name == VOTE_TURN {
        return None;
    }
    if *name == VOTE_OPENED {
        if let Some(tied) = data.get(&AMONG) {
            return Some(Text::new("runoff-opened").with(SEATS, tied));
        }
        let Some(nominee) = data.get(&NOMINEE) else {
            return Some(Text::new(VOTE_OPENED.as_str()));
        };
        let Some(by) = data.get(&BY) else {
            return Some(Text::new("vote-opened-on").with(NOMINEE, nominee));
        };
        let text = Text::new("vote-opened-by").with(NOMINEE, nominee);
        return Some(text.with(BY, by));
    }
    if *name == EXILE_CALLED {
        // Everyone at the table may support it, so the list isn't worth repeating.
        let nominee = data.get(&NOMINEE)?;
        return Some(match data.get(&BY) {
            Some(by) => Text::new("exile-called-by")
                .with(NOMINEE, nominee)
                .with(BY, by),
            None => Text::new(EXILE_CALLED.as_str()).with(NOMINEE, nominee),
        });
    }
    if *name == BALLOT_CAST || *name == BALLOT_RECORDED {
        let vote = data.get(&VOTE_KEY)?;
        // A vote for a player reads differently from a yes, a no or a skip.
        let key = match vote {
            Value::Seat(_) => format!("{name}-for"),
            _ => name.to_string(),
        };
        let mut text = Text::new(key).with(VOTE_KEY, vote);
        if let Some(seat) = data.get(&SEAT) {
            text = text.with(SEAT, seat);
        }
        return Some(text);
    }
    if *name == VOTE_CLOSED {
        let Some(passed) = data.get(&PASSED) else {
            return Some(Text::new(VOTE_CLOSED.as_str()));
        };
        let mut text = Text::new("vote-closed-on").with(PASSED, passed);
        for key in [NOMINEE, YES_KEY, NO_KEY] {
            text = text.with(key.clone(), data.get(&key).unwrap_or(&Value::Unit));
        }
        return Some(text);
    }
    Some(describe::story(name, data))
}

/// How many votes have opened in the whole game, which tells one vote's prompts from another's.
fn opened(events: &[PlayerEvent]) -> usize {
    of_module(events, &VOTE)
        .filter(|(name, _)| **name == VOTE_OPENED || **name == EXILE_CALLED)
        .count()
}

fn pick(ballot: Ballot) -> Pick {
    match ballot {
        Ballot::Yes => Pick::Yes,
        Ballot::No => Pick::No,
        Ballot::Skip => Pick::Skip,
        Ballot::For(seat) => Pick::Seat(seat),
    }
}

fn answer(pick: Pick) -> Answer {
    match pick {
        Pick::Yes => Answer::YesNo(true),
        Pick::No => Answer::YesNo(false),
        Pick::Skip => Answer::Pass,
        Pick::Seat(seat) => Answer::Seats(vec![seat]),
    }
}

fn fewer(count: usize, limit: u32) -> bool {
    u32::try_from(count).is_ok_and(|n| n < limit)
}

fn number(value: Option<&Value>) -> u32 {
    u32::try_from(super::count(value.unwrap_or(&Value::Unit))).unwrap_or(u32::MAX)
}
