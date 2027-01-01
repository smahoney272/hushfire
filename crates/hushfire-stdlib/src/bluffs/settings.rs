//! What a pack sets for [bluffs](super): the actions, what each claims, and what proves a claim.

use std::collections::BTreeSet;

use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::language::store;
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;

use crate::day::seat_fact;
use crate::day::settings::{Fields, SECONDS, SettingsError, wrong};
use crate::setup::ROLE;

const PROOF: Name = name!("proof");
const ZONE: Name = name!("zone");
const ACTIONS: Name = name!("actions");
const ACTION: Name = name!("action");
const CLAIMS: Name = name!("claims");
const TARGET: Name = name!("target");
const BLOCKED_BY: Name = name!("blocked-by");
const WHO_BLOCKS: Name = name!("who-blocks");
const COINS: Name = name!("coins");
const START: Name = name!("start");
const COSTS: Name = name!("costs");
const GAINS: Name = name!("gains");
const TAKES: Name = name!("takes");
const FORCED_AT: Name = name!("forced-at");
/// The most coins any setting can name.
const MOST: u32 = 1000;

/// What makes a claim true.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Proof {
    /// It's the player's role.
    #[default]
    Role,
    /// It's one of the cards the player has in this zone.
    Zone(Name),
}

impl Proof {
    /// Whether what `seat` claims is true.
    pub(super) fn holds(&self, state: &GameState, seat: SeatId, claim: &Name) -> bool {
        let claim = Value::Name(claim.clone());
        match self {
            Self::Role => *seat_fact(state, seat, &ROLE) == claim,
            Self::Zone(zone) => store::zone(state, Subject::Seat(seat), zone).contains(&claim),
        }
    }
}

/// Who can block an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocks {
    /// Whoever it's aimed at.
    Target,
    /// Anyone but the player taking it.
    Anyone,
}

/// Something a player can do on their turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    /// Its name.
    pub name: Name,
    /// What taking it claims, if anything.
    pub claims: Option<Name>,
    /// Whether it's aimed at another player.
    pub target: bool,
    /// What someone can claim to block it.
    pub blocked_by: Vec<Name>,
    /// Who can block it.
    pub who_blocks: Blocks,
    /// How many coins it costs to take.
    pub costs: u32,
    /// How many coins it brings in, if it goes ahead.
    pub gains: u32,
    /// How many coins it takes from its target, if it goes ahead.
    pub takes: u32,
    /// With this many coins, the player can do nothing else.
    pub forced_at: Option<u32>,
}

/// The bluffs module's settings in one phase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluffSettings {
    /// What makes a claim true.
    pub proof: Proof,
    /// The actions, in the order they're offered.
    pub actions: Vec<Action>,
    /// How many coins each player starts with. `None` in a game without coins.
    pub coins: Option<u32>,
    /// How long each answer has.
    pub seconds: Option<u32>,
}

impl BluffSettings {
    /// Reads the settings from a phase plan.
    ///
    /// # Errors
    ///
    /// Returns a [`SettingsError`] if a setting or action is unknown or wrong.
    pub fn parse(settings: &Value) -> Result<Self, SettingsError> {
        let fields = Fields::new(settings, &[PROOF, COINS, ACTIONS, SECONDS])?;
        let coins = fields.get(&COINS).map(start_coins).transpose()?;
        let list = fields
            .get(&ACTIONS)
            .ok_or(SettingsError::Missing(ACTIONS))?;
        let list = list
            .as_list()
            .filter(|list| !list.is_empty())
            .ok_or_else(|| wrong(&ACTIONS, "a list of actions"))?;
        let mut actions: Vec<Action> = Vec::new();
        for entry in list {
            let action = action(entry)?;
            if actions.iter().any(|a| a.name == action.name) {
                return Err(wrong(&ACTION, "a different name for each action"));
            }
            let moves = [(COSTS, action.costs), (GAINS, action.gains)];
            let moves = moves.into_iter().chain([(TAKES, action.takes)]);
            if let Some((key, _)) = moves.into_iter().find(|(_, n)| *n > 0 && coins.is_none()) {
                return Err(SettingsError::Needs(key, COINS));
            }
            actions.push(action);
        }
        Ok(Self {
            proof: proof(&fields)?,
            actions,
            coins,
            seconds: fields.seconds()?,
        })
    }

    /// Everything someone can claim.
    #[must_use]
    pub fn claims(&self) -> BTreeSet<&Name> {
        let actions = self.actions.iter();
        actions
            .flat_map(|a| a.claims.iter().chain(&a.blocked_by))
            .collect()
    }

    pub(super) fn action(&self, name: &Name) -> Option<&Action> {
        self.actions.iter().find(|a| a.name == *name)
    }
}

fn proof(fields: &Fields<'_>) -> Result<Proof, SettingsError> {
    let expected = || wrong(&PROOF, "role, or a zone such as { zone: hand }");
    match fields.get(&PROOF) {
        None => Ok(Proof::Role),
        Some(Value::Name(name)) if *name == ROLE.0 => Ok(Proof::Role),
        Some(zone @ Value::Map(_)) => {
            let zone = Fields::new(zone, &[ZONE])?.name(&ZONE)?;
            zone.map(Proof::Zone).ok_or_else(expected)
        }
        Some(_) => Err(expected()),
    }
}

fn start_coins(coins: &Value) -> Result<u32, SettingsError> {
    let start = Fields::new(coins, &[START])?.int(&START, 0, MOST)?;
    Ok(start.unwrap_or(0))
}

fn action(entry: &Value) -> Result<Action, SettingsError> {
    let allowed = [
        ACTION, CLAIMS, TARGET, BLOCKED_BY, WHO_BLOCKS, COSTS, GAINS, TAKES, FORCED_AT,
    ];
    let fields = Fields::new(entry, &allowed)?;
    let target = fields.flag(&TARGET, false)?;
    let blocked_by = fields.get(&BLOCKED_BY).map(|roles| {
        let roles = roles.as_list().unwrap_or_default().iter();
        let roles: Option<Vec<Name>> = roles.map(|r| r.as_name().cloned()).collect();
        roles
            .filter(|r| !r.is_empty() && r.iter().collect::<BTreeSet<_>>().len() == r.len())
            .ok_or_else(|| wrong(&BLOCKED_BY, "a list of different names"))
    });
    let blocked_by = blocked_by.transpose()?.unwrap_or_default();
    let who = [
        (name!("target"), Blocks::Target),
        (name!("anyone"), Blocks::Anyone),
    ];
    let usual = if target {
        Blocks::Target
    } else {
        Blocks::Anyone
    };
    let who_blocks = fields.choice(&WHO_BLOCKS, &who, usual)?;
    if fields.get(&WHO_BLOCKS).is_some() && blocked_by.is_empty() {
        return Err(SettingsError::Needs(WHO_BLOCKS, BLOCKED_BY));
    }
    if who_blocks == Blocks::Target && !target {
        return Err(SettingsError::Needs(WHO_BLOCKS, TARGET));
    }
    let amount = |key: &Name| Ok(fields.int(key, 1, MOST)?.unwrap_or(0));
    let (costs, takes) = (amount(&COSTS)?, amount(&TAKES)?);
    if takes > 0 && !target {
        return Err(SettingsError::Needs(TAKES, TARGET));
    }
    let forced_at = fields.int(&FORCED_AT, 1, MOST)?;
    if forced_at.is_some() && costs == 0 {
        return Err(SettingsError::Needs(FORCED_AT, COSTS));
    }
    if forced_at.is_some_and(|coins| coins < costs) {
        return Err(wrong(&FORCED_AT, "at least what the action costs"));
    }
    Ok(Action {
        name: fields
            .name(&ACTION)?
            .ok_or(SettingsError::Needs(ACTIONS, ACTION))?,
        claims: fields.name(&CLAIMS)?,
        target,
        blocked_by,
        who_blocks,
        costs,
        gains: amount(&GAINS)?,
        takes,
        forced_at,
    })
}
