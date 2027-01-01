//! Text channels ([ADR 0063](../../../docs/adr/0063-text-chat.md)): who's in each now, and who can
//! write in it. The words people write never reach the engine.
//!
//! A pack declares its channels. One that declares none has the [standard](standard) ones, so every
//! game can be played in text.
//!
//! Visibility: what's here is the authority's. A seat is told only of the channels it's a member of,
//! and nobody but the Narrator is told who the members are.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::event::Event;
use hushfire_engine::id::{BatchIndex, Fact, Name, SeatId};
use hushfire_engine::input::{Actor, Edit, Input};
use hushfire_engine::language::rules::{
    Capability, ChannelDecl, ChannelKind, Rules, When, Whispering, Who,
};
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::plan::PhasePlan;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;

use hushfire_engine::language::run::ChannelSeats;

use crate::abilities::Table;
use crate::day::shown_alive;
use crate::setup::{ROLE, TEAM};
use crate::states::Withheld;

/// Where everyone talks by day.
pub const SQUARE: Name = name!("square");

/// Where the dead talk.
pub const DEAD: Name = name!("dead");

/// Each player's own line with the Narrator.
pub const NARRATOR: Name = name!("narrator");

/// The rooms players start to talk to a few others in. They're off until a setup or a Narrator turns them on.
pub const SIDE_ROOMS: Name = name!("side-rooms");

/// What players whisper to the player next to them. It's off until a setup or a Narrator turns it on.
pub const WHISPERS: Name = name!("whispers");

/// Which channels a Narrator has turned on or off, by name. A truth fact about the game: nobody is told,
/// though whoever was in one sees it come or go.
pub const SWITCHED: Fact = Fact(name!("channels-switched"));

/// The channels the standard library words itself. A pack words any others with `channel-<id>`.
pub const WORDED: [Name; 5] = [SQUARE, DEAD, NARRATOR, SIDE_ROOMS, WHISPERS];

/// Who can whisper to whom.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Whispers {
    /// The neighbours each seat can whisper to. It goes by what everyone knows, and not by who has
    /// secretly been kept from writing.
    pub neighbours: BTreeMap<SeatId, BTreeSet<SeatId>>,
    /// Whether the table is told who is whispering to whom.
    pub noticed: bool,
}

/// What the table sees of a game that its channels go by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Now {
    /// Whether it's night.
    pub night: bool,
    /// Whether a vote is open.
    pub voting: bool,
}

/// A channel as it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Channel {
    /// Its name in the pack.
    pub id: Name,
    /// Whether it's turned on. Nobody is in one that isn't, so only the Narrator knows of it.
    pub on: bool,
    /// Whether anyone in the room can read it, seated or not.
    pub open: bool,
    /// Whether each member has a line of their own with the Narrator.
    pub private: bool,
    /// If it's side rooms, who can be in one now. Everyone sees who's in one, so this goes by what
    /// everyone knows, and not by who has secretly been kept from writing.
    pub rooms: Option<BTreeSet<SeatId>>,
    /// If it's whispers, who can whisper to whom now.
    pub whispers: Option<Whispers>,
    /// Who's in it.
    pub members: BTreeSet<SeatId>,
    /// Which of them can write now.
    pub writers: BTreeSet<SeatId>,
    /// Who can, as far as everyone knows. It leaves in anyone who has secretly been kept from it, and if it's for a
    /// team or a role, everyone, so it doesn't say who has one.
    pub known_writers: BTreeSet<SeatId>,
    /// Who can't hear or read anything in it for now.
    pub deaf: BTreeSet<SeatId>,
    /// Whose name members don't see on what they write. The Narrator does.
    pub anonymous: BTreeSet<SeatId>,
}

impl Channel {
    fn off(id: Name, kind: ChannelKind) -> Self {
        Self {
            id,
            on: false,
            open: false,
            private: false,
            rooms: (kind == ChannelKind::SideRooms).then(BTreeSet::new),
            whispers: (kind == ChannelKind::Whispers).then(Whispers::default),
            members: BTreeSet::new(),
            writers: BTreeSet::new(),
            known_writers: BTreeSet::new(),
            deaf: BTreeSet::new(),
            anonymous: BTreeSet::new(),
        }
    }
}

/// The channels of a pack that declares none: the square for the living by day, the dead's own, each
/// player's line with the Narrator, and side rooms and whispers for the living by day, which start
/// turned off.
#[must_use]
pub fn standard() -> BTreeMap<Name, ChannelDecl> {
    BTreeMap::from([
        (
            SQUARE,
            ChannelDecl {
                who: vec![Who::Everyone],
                write: Some(vec![Who::TheLiving]),
                when: When::Day,
                ..ChannelDecl::default()
            },
        ),
        (
            DEAD,
            ChannelDecl {
                who: vec![Who::TheDead],
                ..ChannelDecl::default()
            },
        ),
        (
            NARRATOR,
            ChannelDecl {
                who: vec![Who::Everyone],
                private: true,
                ..ChannelDecl::default()
            },
        ),
        (
            SIDE_ROOMS,
            ChannelDecl {
                who: vec![Who::Everyone],
                write: Some(vec![Who::TheLiving]),
                when: When::Day,
                kind: ChannelKind::SideRooms,
                off: true,
                ..ChannelDecl::default()
            },
        ),
        (
            WHISPERS,
            ChannelDecl {
                who: vec![Who::Everyone],
                write: Some(vec![Who::TheLiving]),
                when: When::Day,
                kind: ChannelKind::Whispers,
                whispering: Whispering {
                    past_others: true,
                    unnoticed: false,
                },
                off: true,
                ..ChannelDecl::default()
            },
        ),
    ])
}

/// Turns a channel on or off for the rest of the game
/// ([ADR 0090](../../../docs/adr/0090-turning-channels-off.md)).
#[must_use]
pub fn switch(state: &GameState, channel: Name, on: bool) -> Input {
    let mut switched = switched(state);
    switched.insert(channel, Value::Bool(on));
    Input::Edit {
        by: Actor::Facilitator,
        edit: Edit::Truth {
            subject: Subject::Game,
            fact: SWITCHED,
            value: Value::Map(switched),
        },
        reason: None,
    }
}

/// What a Narrator has turned on or off.
fn switched(state: &GameState) -> BTreeMap<Name, Value> {
    match state.truth.get(Subject::Game, &SWITCHED) {
        Some(Value::Map(switched)) => switched.clone(),
        _ => BTreeMap::new(),
    }
}

/// Every channel abilities haven't closed, in order of name, those that are turned off too.
/// `history` is every event so far, and `at` the batch after them.
#[must_use]
pub fn channels(
    rules: &Rules,
    state: &GameState,
    history: &[Event],
    at: BatchIndex,
    now: Now,
) -> Vec<Channel> {
    let table = Table {
        rules,
        state,
        history,
        at,
    };
    let withheld = Withheld::of(Some(rules), state);
    let of_pack = &rules.decls().channels;
    // The rules know nothing of the standard ones, so abilities can't change them.
    let (declared, changeable) = if of_pack.is_empty() {
        (standard(), false)
    } else {
        (of_pack.clone(), true)
    };
    let switched = switched(state);
    let quiet = now.voting && rules.private_talk().not_while_voting;
    // The Narrator's word counts before the setup's, and that before the pack's. A line to the Narrator
    // is always there, since someone may need it for help.
    let turned_on = |id: &Name, decl: &ChannelDecl| {
        let by_narrator = switched.get(id).and_then(Value::as_bool);
        decl.private || by_narrator.or(rules.turns(id)).unwrap_or(!decl.off)
    };
    declared
        .into_iter()
        .filter_map(|(id, decl)| {
            if !turned_on(&id, &decl) {
                return Some(Channel::off(id, decl.kind));
            }
            let by_rules = if changeable {
                table.channel(&id)?
            } else {
                ChannelSeats::default()
            };
            let seats = state.seats.iter().copied();
            let members: BTreeSet<SeatId> = seats
                .filter(|s| among(&decl.who, state, *s) || by_rules.members.contains(s))
                .collect();
            let writable = match &decl.when {
                When::Always => true,
                When::Day => !now.night,
                When::Night => now.night,
                When::Phases(phases) => {
                    let now = state.phase.current();
                    now.is_some_and(|phase| phases.contains(phase))
                }
            };
            let shared = decl.kind == ChannelKind::Shared;
            let writable = writable && (shared || !quiet);
            let write = decl.write.as_ref();
            let shown_to_write =
                |seat: &SeatId| writable && write.is_none_or(|who| among(who, state, *seat));
            let known_to_write =
                |seat: &SeatId| writable && write.is_none_or(|who| known_among(who, state, *seat));
            // Nothing takes away someone's line to the Narrator, which they may need for help.
            let writes = |seat: &SeatId| {
                let may = decl.private || withheld.leaves(*seat, Capability::Write);
                may && shown_to_write(seat)
            };
            let hears = |seat: &SeatId| decl.private || withheld.leaves(*seat, Capability::Hear);
            let shown: BTreeSet<SeatId> = members.iter().copied().filter(shown_to_write).collect();
            Some(Channel {
                on: true,
                open: decl.who.contains(&Who::Everyone) && !decl.private && shared,
                whispers: (decl.kind == ChannelKind::Whispers).then(|| Whispers {
                    neighbours: neighbours(&state.seats, &shown, decl.whispering.past_others),
                    noticed: !decl.whispering.unnoticed,
                }),
                rooms: (decl.kind == ChannelKind::SideRooms).then_some(shown),
                known_writers: members.iter().copied().filter(known_to_write).collect(),
                private: decl.private,
                deaf: members.iter().copied().filter(|s| !hears(s)).collect(),
                writers: members.iter().copied().filter(writes).collect(),
                anonymous: if decl.anonymous {
                    members.clone()
                } else {
                    by_rules.anonymous.into_iter().collect()
                },
                members,
                id,
            })
        })
        .collect()
}

/// Who sits next to each of these seats round the circle, of those among them: the very next seat, or
/// going past any others to the next one that is.
fn neighbours(
    circle: &[SeatId],
    among: &BTreeSet<SeatId>,
    past_others: bool,
) -> BTreeMap<SeatId, BTreeSet<SeatId>> {
    let ring: Vec<SeatId> = if past_others {
        circle
            .iter()
            .copied()
            .filter(|s| among.contains(s))
            .collect()
    } else {
        circle.to_vec()
    };
    let mut found: BTreeMap<SeatId, BTreeSet<SeatId>> = BTreeMap::new();
    let next = ring.iter().cycle().skip(1);
    for (one, other) in ring.iter().zip(next) {
        if one != other && among.contains(one) && among.contains(other) {
            found.entry(*one).or_default().insert(*other);
            found.entry(*other).or_default().insert(*one);
        }
    }
    found
}

/// Whether a seat is any of these.
pub(crate) fn among(who: &[Who], state: &GameState, seat: SeatId) -> bool {
    who.iter().any(|who| match who {
        Who::Everyone => true,
        Who::TheLiving => shown_alive(state, seat),
        Who::TheDead => !shown_alive(state, seat),
        Who::Team(team) => told_truly(state, seat, &TEAM, team),
        Who::Role(role) => told_truly(state, seat, &ROLE, role),
    })
}

/// Whether a seat could be any of these, for all everyone knows.
fn known_among(who: &[Who], state: &GameState, seat: SeatId) -> bool {
    who.iter().any(|who| match who {
        Who::Everyone | Who::Team(_) | Who::Role(_) => true,
        Who::TheLiving => shown_alive(state, seat),
        Who::TheDead => !shown_alive(state, seat),
    })
}

/// Whether a seat has this fact, and was last told that it has. One who wrongly believes it isn't let
/// in on what the others say.
fn told_truly(state: &GameState, seat: SeatId, fact: &Fact, value: &Name) -> bool {
    let about = Subject::Seat(seat);
    let is = |found: &Value| found.as_name() == Some(value);
    let told = state.knowledge.for_seat(seat);
    let told = told.iter().rfind(|k| k.about == about && k.fact == *fact);
    state.truth.get(about, fact).is_some_and(is) && told.is_some_and(|k| is(&k.value))
}

/// What a setup can't turn on or off, of what it does: a channel the game doesn't have, or players' own
/// lines to the Narrator.
#[must_use]
pub fn unswitchable<'a>(declared: &Rules, setup: &'a BTreeMap<Name, bool>) -> Vec<&'a Name> {
    let own = &declared.decls().channels;
    let channels = if own.is_empty() {
        standard()
    } else {
        own.clone()
    };
    let fixed = |id: &&Name| channels.get(*id).is_none_or(|decl| decl.private);
    setup.keys().filter(fixed).collect()
}

/// What's wrong with the channels these rules declare, for games with this plan, by channel.
#[must_use]
pub fn problems(
    plan: &PhasePlan,
    declared: &Rules,
    teams: &BTreeSet<Name>,
    roles: &BTreeSet<Name>,
) -> Vec<(Name, String)> {
    let mut found = Vec::new();
    for (id, decl) in &declared.decls().channels {
        let mut wrong = |problem: String| found.push((id.clone(), problem));
        let who = decl.who.iter().chain(decl.write.iter().flatten());
        unknown(who, teams, roles).for_each(&mut wrong);
        if decl.kind == ChannelKind::SideRooms && (decl.private || decl.anonymous) {
            wrong("side rooms can't be private lines or anonymous".to_owned());
        }
        if decl.kind == ChannelKind::Whispers && (decl.private || decl.anonymous) {
            wrong("whispers can't be private lines or anonymous".to_owned());
        }
        if decl.kind != ChannelKind::Whispers && decl.whispering != Whispering::default() {
            wrong("only a channel of whispers has `whispering`".to_owned());
        }
        if let When::Phases(phases) = &decl.when {
            for phase in phases.iter().filter(|p| plan.phase(p).is_none()) {
                wrong(format!("there's no phase `{}`", phase.0));
            }
        }
    }
    found
}

/// The teams and roles here that a pack doesn't have.
pub(crate) fn unknown<'a>(
    who: impl Iterator<Item = &'a Who>,
    teams: &BTreeSet<Name>,
    roles: &BTreeSet<Name>,
) -> impl Iterator<Item = String> {
    who.filter_map(|who| match who {
        Who::Team(team) if !teams.contains(team) => Some(format!("there's no team `{team}`")),
        Who::Role(role) if !roles.contains(role) => Some(format!("there's no role `{role}`")),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use hushfire_engine::language::rules::{PrivateTalk, RulesDef, StateDecl};

    use super::*;

    const ATTIC: Name = name!("attic");

    fn rules(channels: BTreeMap<Name, ChannelDecl>, setup: &[(Name, bool)]) -> Rules {
        let mut def = RulesDef::default();
        def.decls.channels = channels;
        let rules = Rules::compile(def).unwrap();
        rules.with_channels(setup.iter().cloned().collect())
    }

    fn on(rules: &Rules, state: &GameState, id: &Name) -> bool {
        let all = channels(rules, state, &[], BatchIndex(0), Now::default());
        let found = all.into_iter().find(|c| c.id == *id).unwrap();
        assert_eq!(found.on, !found.members.is_empty());
        found.on
    }

    #[test]
    fn neighbours_are_either_side_round_the_circle() {
        let seats = |all: &[u16]| all.iter().copied().map(SeatId).collect::<Vec<_>>();
        let circle = seats(&[0, 1, 2, 3, 4]);
        let next_to = |among: &[u16], past, seat| {
            let among = seats(among).into_iter().collect();
            let mut found = neighbours(&circle, &among, past);
            let found = found.remove(&SeatId(seat)).unwrap_or_default();
            found.into_iter().collect::<Vec<_>>()
        };
        let all = [0, 1, 2, 3, 4];
        for past in [false, true] {
            assert_eq!(next_to(&all, past, 0), seats(&[1, 4]));
            assert_eq!(next_to(&all, past, 2), seats(&[1, 3]));
        }
        // With seats 1 and 2 out of it.
        assert_eq!(next_to(&[0, 3, 4], false, 0), seats(&[4]));
        assert_eq!(next_to(&[0, 3, 4], true, 0), seats(&[3, 4]));
        assert_eq!(next_to(&[0, 3, 4], true, 1), []);
        // Two are each other's neighbour once, and one alone has none.
        assert_eq!(next_to(&[0, 2], true, 0), seats(&[2]));
        assert_eq!(next_to(&[0], true, 0), []);
    }

    #[test]
    fn a_setup_can_have_nobody_talk_in_private_while_a_vote_is_open() {
        let state = GameState::new(3);
        let setup = [(SIDE_ROOMS, true), (WHISPERS, true)];
        let usual = rules(BTreeMap::new(), &setup);
        let quiet = usual.clone().with_private_talk(PrivateTalk {
            not_while_voting: true,
            ..PrivateTalk::default()
        });
        for (rules, voting, talking) in [
            (&usual, true, true),
            (&quiet, false, true),
            (&quiet, true, false),
        ] {
            let now = Now {
                voting,
                night: false,
            };
            let all = channels(rules, &state, &[], BatchIndex(0), now);
            let find = |id| all.iter().find(|c| c.id == id).unwrap();
            let rooms = find(SIDE_ROOMS).rooms.as_ref().unwrap();
            assert_eq!(!rooms.is_empty(), talking);
            let whispers = find(WHISPERS).whispers.as_ref().unwrap();
            assert_eq!(whispers.neighbours.len(), if talking { 3 } else { 0 });
            assert_eq!(
                find(SQUARE).writers.len(),
                3,
                "they can still talk to everyone"
            );
        }
    }

    #[test]
    fn the_narrators_word_counts_before_the_setups_and_that_before_the_packs() {
        let decl = |off| ChannelDecl {
            who: vec![Who::Everyone],
            off,
            ..ChannelDecl::default()
        };
        let mut state = GameState::new(3);
        for (off, setup, now) in [
            (false, None, true),
            (true, None, false),
            (true, Some(true), true),
            (false, Some(false), false),
        ] {
            let setup: Vec<(Name, bool)> = setup.map(|on| (ATTIC, on)).into_iter().collect();
            let rules = rules(BTreeMap::from([(ATTIC, decl(off))]), &setup);
            assert_eq!(on(&rules, &state, &ATTIC), now, "{off} {setup:?}");
        }
        let rules = rules(BTreeMap::from([(ATTIC, decl(true))]), &[(ATTIC, true)]);
        let switched = Value::Map(BTreeMap::from([(ATTIC, Value::Bool(false))]));
        state.truth.game.insert(SWITCHED, switched);
        assert!(!on(&rules, &state, &ATTIC));
    }

    #[test]
    fn the_usual_channels_can_be_turned_off_but_not_a_line_to_the_narrator() {
        let setup = [(SQUARE, false), (NARRATOR, false)];
        let rules = rules(BTreeMap::new(), &setup);
        let state = GameState::new(3);
        assert!(!on(&rules, &state, &SQUARE));
        assert!(on(&rules, &state, &NARRATOR));
        assert_eq!(unswitchable(&rules, &setup.into()), [&NARRATOR]);
    }

    #[test]
    fn someone_deafened_misses_everything_but_their_line_to_the_narrator() {
        let mut def = RulesDef::default();
        let deafened = StateDecl {
            withholds: [Capability::Hear].into(),
        };
        def.decls.states.insert(name!("deafened"), deafened);
        let rules = Rules::compile(def).unwrap();
        let mut state = GameState::new(3);
        let ana = SeatId(0);
        let told = |on| Event::Announced {
            about: Subject::Seat(ana),
            fact: Fact(name!("state-deafened")),
            value: Value::Bool(on),
        };
        let channel = |state: &GameState, id: Name| {
            let all = channels(&rules, state, &[], BatchIndex(0), Now::default());
            all.into_iter().find(|c| c.id == id).unwrap()
        };
        state.apply(&told(true), BatchIndex(0)).unwrap();
        let square = channel(&state, SQUARE);
        assert_eq!(square.deaf, [ana].into());
        assert!(square.writers.contains(&ana), "they can still talk");
        assert_eq!(channel(&state, NARRATOR).deaf, BTreeSet::new());
        state.apply(&told(false), BatchIndex(0)).unwrap();
        assert_eq!(channel(&state, SQUARE).deaf, BTreeSet::new());
    }

    #[test]
    fn who_everyone_knows_can_write_never_says_who_has_a_role() {
        let state = GameState::new(3);
        let seat = SeatId(0);
        for who in [Who::Team(name!("wolves")), Who::Role(name!("seer"))] {
            assert!(!among(std::slice::from_ref(&who), &state, seat));
            assert!(known_among(&[who], &state, seat));
        }
        assert!(!known_among(&[], &state, seat));
    }
}
