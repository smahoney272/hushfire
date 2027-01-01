//! The vote module's settings: one for each common way votes differ between games.

use hushfire_engine::id::{Fact, Name};
use hushfire_engine::name;
use hushfire_engine::value::Value;

use crate::day::settings::{Fields, SECONDS, SettingsError, wrong};

/// What a vote is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A player nominates someone, and voters say yes or no to that nominee. Several nominations
    /// can happen in a day.
    Nominate,
    /// One vote opens when the phase starts, and each voter picks a living player.
    Choose,
}

/// Who hears a nomination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nominations {
    /// Everyone, as it's made, and the vote on the nominee opens at once.
    Public,
    /// Only whoever made it and the Narrator. When the day's nominations end, each nominee is put
    /// to the vote in turn, and nobody is told who nominated them.
    Private,
}

impl Nominations {
    /// Each by its name in settings.
    const NAMES: [(Name, Self); 2] = [
        (name!("public"), Self::Public),
        (name!("private"), Self::Private),
    ];
}

/// The order ballots are cast in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// Everyone votes at once, in any order.
    Together,
    /// One seat at a time round the circle, starting after the nominee (or at the first seat
    /// when choosing), like hands raised in turn.
    Round,
}

impl Order {
    /// Each by its name in settings.
    const NAMES: [(Name, Self); 2] = [
        (name!("together"), Self::Together),
        (name!("round"), Self::Round),
    ];
}

/// Who sees ballots, and when.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ballots {
    /// Each ballot is public as it's cast.
    Open,
    /// Everyone sees who has voted, but not how, until the vote closes and every ballot is shown.
    HiddenUntilClose,
    /// Everyone sees who has voted. Only the totals are ever shown. The Narrator, as a truth
    /// viewer, still sees every ballot.
    Secret,
}

impl Ballots {
    /// Each kind of ballot by its name in settings, events and abilities' answers.
    pub const NAMES: [(Name, Self); 3] = [
        (name!("open"), Self::Open),
        (name!("hidden-until-close"), Self::HiddenUntilClose),
        (name!("secret"), Self::Secret),
    ];

    /// The kind of ballot with this name.
    #[must_use]
    pub fn named(name: &Name) -> Option<Self> {
        Self::NAMES.iter().find(|(n, _)| n == name).map(|(_, b)| *b)
    }

    /// This kind of ballot's name.
    #[must_use]
    pub fn name(self) -> Name {
        Self::NAMES
            .iter()
            .find(|(_, b)| *b == self)
            .map_or(name!("open"), |(n, _)| n.clone())
    }
}

/// How many votes passing a vote takes. Counts are weighted (see
/// [`VOTE_WEIGHT`](super::VOTE_WEIGHT)), and halves are of the living players.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needed {
    /// More yes than no, or the most votes when choosing.
    Plurality,
    /// More than half of the living.
    MoreThanHalf,
    /// At least half of the living.
    AtLeastHalf,
    /// At least this many.
    AtLeast(u32),
}

/// What happens when votes are tied for the most.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ties {
    /// Nobody is executed.
    NoOne,
    /// One of the tied is picked at random from the game's seed.
    Random,
    /// One more vote, between the tied, where the most votes wins. If that's a tie too, nobody is
    /// executed.
    Runoff,
    /// The Narrator picks one of the tied, or nobody. In a game without one, nobody is executed.
    Narrator,
}

/// When a nominee who passes the vote is executed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolve {
    /// As soon as the vote passes. Voting is over for the day.
    AtOnce,
    /// When the day's voting is resolved: the nominee with the most votes, if they passed, is
    /// executed. A later nominee needs more votes to take their place, and equal votes tie.
    EndOfDay,
}

/// What happens to the player a vote falls on
/// ([voting.md choice 3](../../../../../docs/design/voting.md#choice-3-votes-that-dont-execute)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// They're executed: they die, and abilities that react to a death do.
    Execute,
    /// Everyone is told who was chosen, or that nobody was, and nothing else happens. The pack's
    /// phase plan and abilities decide what it means.
    Announce,
}

/// Whether dead players vote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeadVotes {
    /// They don't.
    None,
    /// Once for the rest of the game. A yes, or a pick when choosing, spends it. Once it's spent
    /// they leave the list of voters, except under secret ballots, where they stay on it and may
    /// only vote no, so that nobody can tell how they voted.
    Once,
    /// They vote like the living.
    Full,
}

/// Whether what abilities grant a dead player counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeadAbilities {
    /// It doesn't: the dead nominate never, and vote as [`DeadVotes`] says.
    Ignored,
    /// It does. A dead player whose abilities answer the [`NOMINATIONS`](super::NOMINATIONS) query
    /// for it may nominate that many times a day. One whose abilities give its ballot a weight
    /// above nothing, answering the [`VOTE_WEIGHT`](super::VOTE_WEIGHT) query, votes on every vote
    /// whatever [`DeadVotes`] says, and its ballot isn't spent.
    Count,
}

/// The vote module's settings in one phase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoteSettings {
    /// What the vote is about. Default: nominate.
    pub kind: Kind,
    /// Who hears a nomination. Default: public. Only for nominations.
    pub nominations: Nominations,
    /// The order ballots are cast in. Default: together.
    pub order: Order,
    /// Who sees ballots, and when. Default: open.
    pub ballots: Ballots,
    /// What passing takes. Default: more than half.
    pub needed: Needed,
    /// What happens on a tie. Default: no one.
    pub ties: Ties,
    /// When a passed nominee is executed. Default: at once. Only for nominations.
    pub resolve: Resolve,
    /// What happens to the player the vote falls on. Default: execute.
    pub outcome: Outcome,
    /// Whether players may call for exile: a show of support, beside the day's vote, whose
    /// nominee dies without being executed. Default: false.
    pub exile: bool,
    /// Whether a voter may skip: abstain on a nominee, or vote for nobody when choosing.
    /// Default: false.
    pub skip: bool,
    /// Whether a voter may change their ballot until the vote closes. A vote that allows changes
    /// closes only when the Narrator, host or a timer closes it. Default: false. Not with round
    /// order.
    pub change_votes: bool,
    /// How many nominations each player may make in a day. Default: 1.
    pub nominations_per_seat: u32,
    /// How many times each player may be nominated in a day. Default: 1.
    pub nominations_per_nominee: u32,
    /// Whether dead players vote. Default: none.
    pub dead_votes: DeadVotes,
    /// Whether what abilities grant a dead player counts. Default: ignored. Not with secret
    /// ballots and one dead vote, where a seat's screen couldn't tell its weighed ballot from a
    /// spent one.
    pub dead_abilities: DeadAbilities,
    /// A seat fact announced to everyone when that seat is executed, such as its role. Default:
    /// nothing is revealed. Not with `outcome: announce`, where nobody is executed.
    pub reveal: Option<Fact>,
    /// How long a vote stays open, in seconds, an exile's show of hands included. When
    /// [`VOTE_TIMER`](super::VOTE_TIMER) runs out, it's counted as it stands. Default: until everyone has voted, or
    /// whoever runs the game closes it.
    pub seconds: Option<u32>,
}

impl Default for VoteSettings {
    fn default() -> Self {
        Self {
            kind: Kind::Nominate,
            nominations: Nominations::Public,
            order: Order::Together,
            ballots: Ballots::Open,
            needed: Needed::MoreThanHalf,
            ties: Ties::NoOne,
            resolve: Resolve::AtOnce,
            outcome: Outcome::Execute,
            exile: false,
            skip: false,
            change_votes: false,
            nominations_per_seat: 1,
            nominations_per_nominee: 1,
            dead_votes: DeadVotes::None,
            dead_abilities: DeadAbilities::Ignored,
            reveal: None,
            seconds: None,
        }
    }
}

const KIND: Name = name!("kind");
const NOMINATIONS: Name = name!("nominations");
const ORDER: Name = name!("order");
const BALLOTS: Name = name!("ballots");
const NEEDED: Name = name!("needed");
const TIES: Name = name!("ties");
const RESOLVE: Name = name!("resolve");
const OUTCOME: Name = name!("outcome");
const EXILE: Name = name!("exile");
const SKIP: Name = name!("skip");
const CHANGE_VOTES: Name = name!("change-votes");
const PER_SEAT: Name = name!("nominations-per-seat");
const PER_NOMINEE: Name = name!("nominations-per-nominee");
const DEAD_VOTES: Name = name!("dead-votes");
const DEAD_ABILITIES: Name = name!("dead-abilities");
const REVEAL: Name = name!("reveal");

/// The most nominations a setting may allow per seat or nominee in a day.
const MAX_NOMINATIONS: u32 = 100;

impl VoteSettings {
    /// Reads the settings from a phase plan. `Unit` means every default.
    ///
    /// # Errors
    ///
    /// Returns a [`SettingsError`] if a setting is unknown or wrong, or two can't be combined:
    /// `change-votes` with round order, `resolve: end-of-day` or private nominations with choosing,
    /// `dead-abilities: count` with secret ballots and one dead vote, or `reveal` with
    /// `outcome: announce`.
    pub fn parse(settings: &Value) -> Result<Self, SettingsError> {
        let f = Fields::new(
            settings,
            &[
                KIND,
                NOMINATIONS,
                ORDER,
                BALLOTS,
                NEEDED,
                TIES,
                RESOLVE,
                OUTCOME,
                EXILE,
                SKIP,
                CHANGE_VOTES,
                PER_SEAT,
                PER_NOMINEE,
                DEAD_VOTES,
                DEAD_ABILITIES,
                REVEAL,
                SECONDS,
            ],
        )?;
        let d = Self::default();
        let parsed = Self {
            kind: f.choice(
                &KIND,
                &[
                    (name!("nominate"), Kind::Nominate),
                    (name!("choose"), Kind::Choose),
                ],
                d.kind,
            )?,
            nominations: f.choice(&NOMINATIONS, &Nominations::NAMES, d.nominations)?,
            order: f.choice(&ORDER, &Order::NAMES, d.order)?,
            ballots: f.choice(&BALLOTS, &Ballots::NAMES, d.ballots)?,
            needed: needed(f.get(&NEEDED), d.needed)?,
            ties: f.choice(
                &TIES,
                &[
                    (name!("no-one"), Ties::NoOne),
                    (name!("random"), Ties::Random),
                    (name!("runoff"), Ties::Runoff),
                    (name!("narrator"), Ties::Narrator),
                ],
                d.ties,
            )?,
            resolve: f.choice(
                &RESOLVE,
                &[
                    (name!("at-once"), Resolve::AtOnce),
                    (name!("end-of-day"), Resolve::EndOfDay),
                ],
                d.resolve,
            )?,
            outcome: f.choice(
                &OUTCOME,
                &[
                    (name!("execute"), Outcome::Execute),
                    (name!("announce"), Outcome::Announce),
                ],
                d.outcome,
            )?,
            exile: f.flag(&EXILE, d.exile)?,
            skip: f.flag(&SKIP, d.skip)?,
            change_votes: f.flag(&CHANGE_VOTES, d.change_votes)?,
            nominations_per_seat: f
                .int(&PER_SEAT, 1, MAX_NOMINATIONS)?
                .unwrap_or(d.nominations_per_seat),
            nominations_per_nominee: f
                .int(&PER_NOMINEE, 1, MAX_NOMINATIONS)?
                .unwrap_or(d.nominations_per_nominee),
            dead_votes: f.choice(
                &DEAD_VOTES,
                &[
                    (name!("none"), DeadVotes::None),
                    (name!("once"), DeadVotes::Once),
                    (name!("full"), DeadVotes::Full),
                ],
                d.dead_votes,
            )?,
            dead_abilities: f.choice(
                &DEAD_ABILITIES,
                &[
                    (name!("ignored"), DeadAbilities::Ignored),
                    (name!("count"), DeadAbilities::Count),
                ],
                d.dead_abilities,
            )?,
            reveal: f.name(&REVEAL)?.map(Fact),
            seconds: f.seconds()?,
        };
        parsed.combined()
    }

    /// These settings, unless two of them can't be combined.
    fn combined(self) -> Result<Self, SettingsError> {
        if self.change_votes && self.order == Order::Round {
            return Err(SettingsError::Conflict(CHANGE_VOTES, ORDER));
        }
        if self.kind == Kind::Choose && self.resolve == Resolve::EndOfDay {
            return Err(SettingsError::Conflict(RESOLVE, KIND));
        }
        if self.kind == Kind::Choose && self.nominations == Nominations::Private {
            return Err(SettingsError::Conflict(NOMINATIONS, KIND));
        }
        if self.dead_abilities == DeadAbilities::Count
            && self.ballots == Ballots::Secret
            && self.dead_votes == DeadVotes::Once
        {
            return Err(SettingsError::Conflict(DEAD_ABILITIES, BALLOTS));
        }
        if self.reveal.is_some() && self.outcome == Outcome::Announce {
            return Err(SettingsError::Conflict(REVEAL, OUTCOME));
        }
        Ok(self)
    }
}

impl Needed {
    /// Reads a value written as the `needed` setting is: a name, or a whole number from 1.
    #[must_use]
    pub fn read(value: &Value) -> Option<Self> {
        needed(Some(value), Self::Plurality).ok()
    }

    /// As the `needed` setting is written.
    #[must_use]
    pub fn to_value(self) -> Value {
        match self {
            Self::Plurality => Value::Name(name!("plurality")),
            Self::MoreThanHalf => Value::Name(name!("more-than-half")),
            Self::AtLeastHalf => Value::Name(name!("at-least-half")),
            Self::AtLeast(n) => Value::Int(i64::from(n)),
        }
    }
}

fn needed(value: Option<&Value>, default: Needed) -> Result<Needed, SettingsError> {
    let Some(value) = value else {
        return Ok(default);
    };
    let parsed = match value {
        Value::Int(n) => u32::try_from(*n)
            .ok()
            .filter(|n| *n >= 1)
            .map(Needed::AtLeast),
        Value::Name(n) => match n.as_str() {
            "plurality" => Some(Needed::Plurality),
            "more-than-half" => Some(Needed::MoreThanHalf),
            "at-least-half" => Some(Needed::AtLeastHalf),
            _ => None,
        },
        _ => None,
    };
    parsed.ok_or_else(|| {
        wrong(
            &NEEDED,
            "one of plurality, more-than-half, at-least-half, or a whole number from 1",
        )
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn settings(entries: &[(Name, Value)]) -> Value {
        Value::Map(entries.iter().cloned().collect::<BTreeMap<_, _>>())
    }

    #[test]
    fn no_settings_gives_a_nominate_and_vote_by_open_majority() {
        assert_eq!(
            VoteSettings::parse(&Value::Unit),
            Ok(VoteSettings::default())
        );
    }

    #[test]
    fn every_setting_can_be_given() {
        let s = settings(&[
            (KIND, Value::Name(name!("choose"))),
            (NOMINATIONS, Value::Name(name!("public"))),
            (ORDER, Value::Name(name!("round"))),
            (BALLOTS, Value::Name(name!("secret"))),
            (NEEDED, Value::Int(3)),
            (TIES, Value::Name(name!("random"))),
            (OUTCOME, Value::Name(name!("execute"))),
            (EXILE, Value::Bool(true)),
            (SKIP, Value::Bool(true)),
            (PER_SEAT, Value::Int(2)),
            (PER_NOMINEE, Value::Int(3)),
            (DEAD_VOTES, Value::Name(name!("once"))),
            (DEAD_ABILITIES, Value::Name(name!("ignored"))),
            (REVEAL, Value::Name(name!("role"))),
            (SECONDS, Value::Int(90)),
        ]);
        assert_eq!(
            VoteSettings::parse(&s),
            Ok(VoteSettings {
                kind: Kind::Choose,
                nominations: Nominations::Public,
                order: Order::Round,
                ballots: Ballots::Secret,
                needed: Needed::AtLeast(3),
                ties: Ties::Random,
                resolve: Resolve::AtOnce,
                outcome: Outcome::Execute,
                exile: true,
                skip: true,
                change_votes: false,
                nominations_per_seat: 2,
                nominations_per_nominee: 3,
                dead_votes: DeadVotes::Once,
                dead_abilities: DeadAbilities::Ignored,
                reveal: Some(Fact(name!("role"))),
                seconds: Some(90),
            })
        );
    }

    #[test]
    fn counting_dead_abilities_with_one_secret_dead_vote_is_refused() {
        let s = settings(&[
            (DEAD_ABILITIES, Value::Name(name!("count"))),
            (BALLOTS, Value::Name(name!("secret"))),
            (DEAD_VOTES, Value::Name(name!("once"))),
        ]);
        assert_eq!(
            VoteSettings::parse(&s),
            Err(SettingsError::Conflict(DEAD_ABILITIES, BALLOTS))
        );
    }

    #[test]
    fn a_vote_that_only_announces_has_nothing_to_reveal() {
        let announce = settings(&[(OUTCOME, Value::Name(name!("announce")))]);
        assert_eq!(
            VoteSettings::parse(&announce).map(|s| s.outcome),
            Ok(Outcome::Announce)
        );
        let s = settings(&[
            (OUTCOME, Value::Name(name!("announce"))),
            (REVEAL, Value::Name(name!("role"))),
        ]);
        assert_eq!(
            VoteSettings::parse(&s),
            Err(SettingsError::Conflict(REVEAL, OUTCOME))
        );
    }

    #[test]
    fn changing_votes_in_turn_is_refused() {
        let s = settings(&[
            (ORDER, Value::Name(name!("round"))),
            (CHANGE_VOTES, Value::Bool(true)),
        ]);
        assert_eq!(
            VoteSettings::parse(&s),
            Err(SettingsError::Conflict(CHANGE_VOTES, ORDER))
        );
    }

    #[test]
    fn choosing_resolves_at_once() {
        let s = settings(&[
            (KIND, Value::Name(name!("choose"))),
            (RESOLVE, Value::Name(name!("end-of-day"))),
        ]);
        assert_eq!(
            VoteSettings::parse(&s),
            Err(SettingsError::Conflict(RESOLVE, KIND))
        );
    }

    #[test]
    fn private_nominations_need_nominations() {
        let private = (NOMINATIONS, Value::Name(name!("private")));
        let s = settings(&[private.clone(), (KIND, Value::Name(name!("choose")))]);
        assert_eq!(
            VoteSettings::parse(&s),
            Err(SettingsError::Conflict(NOMINATIONS, KIND))
        );
        let parsed = VoteSettings::parse(&settings(&[private])).unwrap();
        assert_eq!(parsed.nominations, Nominations::Private);
    }

    #[test]
    fn needed_takes_a_name_or_a_positive_number() {
        for bad in [Value::Int(0), Value::Name(name!("most")), Value::Bool(true)] {
            let s = settings(&[(NEEDED, bad)]);
            assert!(matches!(
                VoteSettings::parse(&s),
                Err(SettingsError::Wrong { .. })
            ));
        }
        let s = settings(&[(NEEDED, Value::Name(name!("at-least-half")))]);
        assert_eq!(VoteSettings::parse(&s).unwrap().needed, Needed::AtLeastHalf);
    }

    /// What abilities answer is read as the setting is, and written back the same way.
    #[test]
    fn what_a_vote_needs_reads_and_writes_as_the_setting_does() {
        for needed in [
            Needed::Plurality,
            Needed::MoreThanHalf,
            Needed::AtLeastHalf,
            Needed::AtLeast(1),
        ] {
            assert_eq!(Needed::read(&needed.to_value()), Some(needed));
        }
        for bad in [Value::Int(0), Value::Name(name!("most")), Value::Unit] {
            assert_eq!(Needed::read(&bad), None, "{bad:?}");
        }
    }
}
