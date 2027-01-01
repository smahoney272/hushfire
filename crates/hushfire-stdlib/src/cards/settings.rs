//! What a pack sets for [cards](super): the steps, and who each is for.

use std::collections::BTreeMap;

use hushfire_engine::id::{Fact, Name};
use hushfire_engine::name;
use hushfire_engine::value::Value;

use super::{CARD, HAND};
use crate::day::ALIVE;
use crate::day::settings::{Fields, SECONDS, SettingsError, wrong};
use crate::setup::{ROLE, TEAM};

const STEPS: Name = name!("steps");
const FILL: Name = name!("fill");
const WITH: Name = name!("with");
const DEAL: Name = name!("deal");
const FROM: Name = name!("from");
const UP_TO: Name = name!("up-to");
const REFILL: Name = name!("refill");
const PUT: Name = name!("put");
const TO: Name = name!("to");
const SHOWN: Name = name!("shown");
const SHUFFLE: Name = name!("shuffle");
const HAND_TO: Name = name!("hand-to");
const OUT: Name = name!("out");
const WHO: Name = name!("who");
const MARKED: Name = name!("marked");
const TURNS: Name = name!("turns");
const KEPT_IN: Name = name!("kept-in");
/// The most cards of one kind, or in one step.
const MOST: u32 = 200;

/// Who a step is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Who {
    /// Everyone playing.
    Everyone,
    /// Whoever leads.
    Leader,
    /// The last team approved.
    Team,
    /// Whoever has a marker of this kind, once for each.
    Marked(Name),
}

/// One thing to do with cards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Put these cards in a zone, shuffled, in place of what's there.
    Fill {
        /// The zone.
        zone: Name,
        /// How many of each.
        cards: BTreeMap<Name, u32>,
    },
    /// Deal from the top of a zone into hands.
    Deal {
        /// Who gets them.
        who: Who,
        /// How many each.
        count: u32,
        /// Whether `count` is how many they end up with.
        up_to: bool,
        /// The zone.
        from: Name,
        /// The zone that's shuffled in when there aren't enough.
        refill: Option<Name>,
    },
    /// Each picks cards from their hand to put in a zone.
    Put {
        /// Who picks.
        who: Who,
        /// How many each.
        count: u32,
        /// The zone.
        to: Name,
        /// Whether everyone sees them.
        shown: bool,
        /// Whether the zone is shuffled afterwards.
        shuffle: bool,
    },
    /// Someone gives another their whole hand.
    HandTo {
        /// Who gives it.
        who: Who,
        /// Who gets it.
        to: Who,
    },
    /// Whoever holds one of these cards joins the team it's for.
    Turns(BTreeMap<Name, Name>),
    /// Whoever has no cards left is out.
    OutEmptyHanded,
}

/// The cards module's settings in one phase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardsSettings {
    /// What to do, in order.
    pub steps: Vec<Step>,
    /// Which of a player's zones these cards are in.
    pub kept_in: Name,
    /// How long each choice has.
    pub seconds: Option<u32>,
}

impl CardsSettings {
    /// Reads the settings from a phase plan.
    ///
    /// # Errors
    ///
    /// Returns a [`SettingsError`] if a setting or step is unknown or wrong.
    pub fn parse(settings: &Value) -> Result<Self, SettingsError> {
        let fields = Fields::new(settings, &[STEPS, KEPT_IN, SECONDS])?;
        let kept_in = fields.name(&KEPT_IN)?.unwrap_or(HAND);
        // What a player is told is named after the zone, and these already mean something.
        if [CARD, ROLE, TEAM, ALIVE]
            .iter()
            .any(|fact| fact.0 == kept_in)
        {
            return Err(wrong(&KEPT_IN, "a name of its own, such as loyalty"));
        }
        let steps = fields.get(&STEPS).ok_or(SettingsError::Missing(STEPS))?;
        let steps = steps
            .as_list()
            .filter(|steps| !steps.is_empty())
            .ok_or_else(|| wrong(&STEPS, "a list of steps"))?;
        Ok(Self {
            kept_in,
            steps: steps.iter().map(step).collect::<Result<_, _>>()?,
            seconds: fields.seconds()?,
        })
    }

    /// What a player is told their cards are: a fact named after where they're kept.
    pub(super) fn told_as(&self) -> Fact {
        if self.kept_in == HAND {
            CARD
        } else {
            Fact(self.kept_in.clone())
        }
    }

    /// The teams that cards send players to.
    pub(super) fn teams(&self) -> impl Iterator<Item = &Name> {
        let turns = self.steps.iter().filter_map(|step| match step {
            Step::Turns(teams) => Some(teams.values()),
            _ => None,
        });
        turns.flatten()
    }

    /// Whether any step asks a player for a choice.
    pub(super) fn asks(&self) -> bool {
        self.steps.iter().any(|s| matches!(s, Step::Put { .. }))
    }
}

fn step(entry: &Value) -> Result<Step, SettingsError> {
    let is = |key: &Name| entry.get(key).is_some();
    if is(&FILL) {
        let fields = Fields::new(entry, &[FILL, WITH])?;
        let cards = fields.get(&WITH).ok_or(SettingsError::Needs(FILL, WITH))?;
        Ok(Step::Fill {
            zone: needed(&fields, &FILL)?,
            cards: piles(cards)?,
        })
    } else if is(&DEAL) {
        let fields = Fields::new(entry, &[DEAL, WHO, UP_TO, FROM, REFILL])?;
        Ok(Step::Deal {
            who: who(&fields, &WHO)?,
            count: count(&fields, &DEAL)?,
            up_to: fields.flag(&UP_TO, false)?,
            from: fields.name(&FROM)?.unwrap_or(name!("deck")),
            refill: fields.name(&REFILL)?,
        })
    } else if is(&PUT) {
        let fields = Fields::new(entry, &[PUT, WHO, TO, SHOWN, SHUFFLE])?;
        Ok(Step::Put {
            who: who(&fields, &WHO)?,
            count: count(&fields, &PUT)?,
            to: fields.name(&TO)?.unwrap_or(name!("discard")),
            shown: fields.flag(&SHOWN, false)?,
            shuffle: fields.flag(&SHUFFLE, false)?,
        })
    } else if is(&HAND_TO) {
        let fields = Fields::new(entry, &[HAND_TO, WHO])?;
        let (from, to) = (who(&fields, &WHO)?, who(&fields, &HAND_TO)?);
        if from == Who::Everyone || to == Who::Everyone {
            return Err(wrong(&HAND_TO, "from one player to another"));
        }
        Ok(Step::HandTo { who: from, to })
    } else if is(&TURNS) {
        let fields = Fields::new(entry, &[TURNS])?;
        let expected = || {
            wrong(
                &TURNS,
                "a team for each card, such as { turncoat: raiders }",
            )
        };
        let teams = fields.get(&TURNS).and_then(Value::as_map);
        let teams = teams.filter(|t| !t.is_empty()).ok_or_else(expected)?.iter();
        let teams = teams.map(|(card, team)| Some((card.clone(), team.as_name()?.clone())));
        let teams: Option<_> = teams.collect();
        teams.map(Step::Turns).ok_or_else(expected)
    } else if is(&OUT) {
        let fields = Fields::new(entry, &[OUT])?;
        let step = [(name!("empty-handed"), ())];
        fields.choice(&OUT, &step, ())?;
        Ok(Step::OutEmptyHanded)
    } else {
        let steps = "steps that each start with fill, deal, put, hand-to, turns or out";
        Err(wrong(&STEPS, steps))
    }
}

fn needed(fields: &Fields<'_>, key: &Name) -> Result<Name, SettingsError> {
    fields.name(key)?.ok_or_else(|| wrong(key, "a name"))
}

fn count(fields: &Fields<'_>, key: &Name) -> Result<u32, SettingsError> {
    let count = fields.int(key, 1, MOST)?;
    count.ok_or_else(|| wrong(key, "a whole number"))
}

fn who(fields: &Fields<'_>, key: &Name) -> Result<Who, SettingsError> {
    let expected = || wrong(key, "everyone, leader, team, or { marked: … }");
    match fields.get(key) {
        None => Ok(Who::Everyone),
        Some(Value::Name(name)) => match name.as_str() {
            "everyone" => Ok(Who::Everyone),
            "leader" => Ok(Who::Leader),
            "team" => Ok(Who::Team),
            _ => Err(expected()),
        },
        Some(marked @ Value::Map(_)) => {
            let kind = Fields::new(marked, &[MARKED])?.name(&MARKED)?;
            kind.map(Who::Marked).ok_or_else(expected)
        }
        Some(_) => Err(expected()),
    }
}

/// How many of each card, such as `{steward: 3}`.
fn piles(cards: &Value) -> Result<BTreeMap<Name, u32>, SettingsError> {
    let expected = || {
        wrong(
            &WITH,
            "how many there are of each card, such as { rope: 6 }",
        )
    };
    let cards = cards
        .as_map()
        .filter(|cards| !cards.is_empty())
        .ok_or_else(expected)?;
    cards
        .iter()
        .map(|(card, n)| {
            let n = n.as_int().and_then(|n| u32::try_from(n).ok());
            let n = n.filter(|n| (1..=MOST).contains(n)).ok_or_else(expected)?;
            Ok((card.clone(), n))
        })
        .collect()
}
