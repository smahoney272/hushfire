//! Where everyone in a room talks aloud: the square, or one private place at a time.
//!
//! It follows the game's text channels, so whoever could write to someone can talk to them, and nobody else can.
//! Each player is in the first of these they can be in:
//!
//! 1. a private talk with the Narrator, or their own line to them, while a Narrator is there;
//! 2. a side room;
//! 3. the square, if they can talk in it;
//! 4. a channel of their own, such as their team's at night or the dead's.
//!
//! Whispers to a neighbour stay in writing. Where a setup has the Narrator hear private talk, they can listen in a side
//! room without talking there.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_board::Channel as GameChannel;
use hushfire_engine::id::SeatId;

use super::{Place, Speaks};
use crate::room::protocol::voice::Film;
use crate::room::protocol::{Channel, PersonId};

/// Someone in the room.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Someone {
    /// The seat they hold, if they do.
    pub seat: Option<SeatId>,
    /// Whether they run the game.
    pub narrator: bool,
    /// Where they've gone, if they run it.
    pub goes: Option<Channel>,
    /// Whether their camera is on.
    pub camera: bool,
    /// Whether the square may see it: whoever leads the room lets everyone's be seen there, or lets them sign.
    pub camera_in_square: bool,
}

/// The game being played, as far as talking goes.
#[derive(Debug, Clone, Copy)]
pub struct Game<'a> {
    /// Its channels.
    pub channels: &'a [GameChannel],
    /// Who's in each side room.
    pub side_rooms: &'a [Vec<SeatId>],
    /// The Narrator's private talks that are going on.
    pub talks: &'a [BTreeSet<SeatId>],
    /// Whether the Narrator hears private talk, which everyone was told before the game.
    pub overheard: bool,
    /// Whether people in a side room see each other's cameras, and the square doesn't.
    pub side_cameras: bool,
    /// Whether every camera pauses while the Narrator talks to a player in private.
    pub pauses: bool,
}

/// Where someone is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Where {
    /// Where their voice goes, and whether the square hears them.
    pub place: Place,
    /// The channel they're in, if it isn't the square.
    pub channel: Option<Channel>,
    /// Whether that's only for writing.
    pub text_only: bool,
    /// Whether every camera is paused for a private talk, which is the same for everyone.
    pub paused: bool,
}

/// A private place, and the seats in it. Two side rooms are the same channel, with others in it.
type Spot = (Channel, BTreeSet<SeatId>);

/// Where everyone is, in a game or in none. `may_talk` says whether two people may talk aloud in private. If any two
/// in a place may not, nobody talks aloud there. Nor do they while someone in it is seen by the square, which would see them
/// talk to nobody.
#[must_use]
pub fn places(
    people: &BTreeMap<PersonId, Someone>,
    game: Option<Game<'_>>,
    may_talk: impl Fn(PersonId, PersonId) -> bool,
) -> BTreeMap<PersonId, Where> {
    let Some(game) = game else {
        let everyone = people
            .iter()
            .map(|(id, who)| (*id, in_square(true, true, who.seen_in_square())));
        return everyone.collect();
    };
    let mut spots: BTreeMap<PersonId, Spot> = people
        .iter()
        .filter_map(|(id, who)| Some((*id, game.spot(people, who)?)))
        .collect();
    // Listening mustn't stop a talk. A Narrator who couldn't talk to everyone there isn't let in.
    let listening = |id: &PersonId, spot: &Spot| people[id].narrator && game.is_side_room(&spot.0);
    let kept_out: Vec<PersonId> = spots
        .iter()
        .filter(|(id, spot)| listening(id, spot))
        .filter(|(id, spot)| {
            let mut others = spots.iter().filter(|(other, s)| other != id && s == spot);
            others.any(|(other, _)| !may_talk(**id, *other) || !may_talk(*other, **id))
        })
        .map(|(id, _)| *id)
        .collect();
    spots.retain(|id, _| !kept_out.contains(id));
    let paused = game.pauses && spots.values().any(|spot| game.is_talk(spot));
    let asleep = paused || is_square_closed(game.channels);
    // Everyone can see who's in a side room. So the square sees nobody who is, wherever else they've secretly gone.
    let films = |who: &Someone| {
        let beside = game.side_cameras && who.seat.is_some_and(|seat| game.is_beside(seat));
        who.seen_in_square().filter(|_| !asleep && !beside)
    };
    let mut found = BTreeMap::new();
    for (id, who) in people {
        let shown = who.narrator || who.seat.is_some_and(|seat| game.square_hears(seat));
        let Some(spot) = spots.get(id) else {
            let talks = who.narrator || who.seat.is_some_and(|seat| game.in_square(seat));
            let there = in_square(talks, shown, films(who));
            found.insert(*id, Where { paused, ..there });
            continue;
        };
        let there = spots.iter().filter(|(_, s)| *s == spot).map(|(id, _)| *id);
        let there: Vec<PersonId> = there.collect();
        let pairs = there.iter().flat_map(|a| there.iter().map(move |b| (a, b)));
        let seen = |id: &PersonId| films(&people[id]).is_some() && !listening(id, spot);
        let text_only = game.is_unnamed(&spot.0)
            || there.iter().any(seen)
            || !pairs.filter(|(a, b)| a != b).all(|(a, b)| may_talk(*a, *b));
        let listens = listening(id, spot);
        let talks = !text_only
            && !listens
            && (who.narrator || who.seat.is_some_and(|s| game.writes(&spot.0, s)));
        let together = game.side_cameras && game.is_side_room(&spot.0) && who.seat.is_some();
        let company = there.into_iter().filter(|other| other != id).collect();
        let place = Place {
            speaks: if talks {
                Speaks::Private(company)
            } else {
                Speaks::Nowhere
            },
            in_square: shown,
            camera: films(who)
                .or_else(|| (together && who.camera && !asleep).then_some(Film::Private)),
        };
        // Two side rooms are the same channel, so whoever listens is told whose they chose.
        let channel = who
            .goes
            .clone()
            .filter(|_| listens)
            .or_else(|| Some(spot.0.clone()));
        found.insert(
            *id,
            Where {
                place,
                channel,
                text_only,
                paused,
            },
        );
    }
    found
}

const fn in_square(talks: bool, shown: bool, camera: Option<Film>) -> Where {
    Where {
        place: Place {
            speaks: if talks {
                Speaks::Square
            } else {
                Speaks::Nowhere
            },
            in_square: shown,
            camera,
        },
        channel: None,
        text_only: false,
        paused: false,
    }
}

impl Someone {
    /// Their camera, where the square may see it.
    fn seen_in_square(&self) -> Option<Film> {
        (self.camera && self.camera_in_square).then_some(Film::Square)
    }
}

impl Game<'_> {
    /// Whether someone is in a side room with anyone, which everyone can see.
    fn is_beside(&self, seat: SeatId) -> bool {
        let mut rooms = self.side_rooms.iter().filter(|room| room.len() > 1);
        rooms.any(|room| room.contains(&seat))
    }

    fn channel(&self, of: &Channel) -> Option<&GameChannel> {
        self.channels.iter().find(|c| Some(&c.id) == of.id.as_ref())
    }

    fn is_side_room(&self, channel: &Channel) -> bool {
        self.channel(channel).is_some_and(|c| c.rooms.is_some())
    }

    /// Whether it's the Narrator's private talk with some players, which nobody else is told of.
    fn is_talk(&self, (channel, _): &Spot) -> bool {
        !self.is_side_room(channel) && (channel.line.is_some() || !channel.among.is_empty())
    }

    /// Whether a player can talk in the square now.
    fn in_square(&self, seat: SeatId) -> bool {
        let mut open = self.channels.iter().filter(|c| c.open);
        open.any(|c| c.writers.contains(&seat))
    }

    /// Whether they can as far as everyone knows, though someone may secretly be kept from it.
    fn square_hears(&self, seat: SeatId) -> bool {
        is_heard(self.channels, seat)
    }

    /// Whether people in a channel don't see who says what. A voice would tell them.
    fn is_unnamed(&self, channel: &Channel) -> bool {
        self.channel(channel)
            .is_some_and(|c| !c.anonymous.is_empty())
    }

    /// Whether a player who's in a channel can write in it now. The Narrator's own talks have no channel in the game.
    fn writes(&self, channel: &Channel, seat: SeatId) -> bool {
        channel.id.is_none()
            || self
                .channel(channel)
                .is_some_and(|c| c.writers.contains(&seat))
    }

    /// The private place someone is in, if they're in one.
    fn spot(&self, people: &BTreeMap<PersonId, Someone>, who: &Someone) -> Option<Spot> {
        if who.narrator {
            return self.visited(who.goes.as_ref()?);
        }
        let seat = who.seat?;
        let visits = people.values().filter(|p| p.narrator);
        let visits = visits.filter_map(|p| self.visited(p.goes.as_ref()?));
        let visits: BTreeSet<Spot> = visits.filter(|(_, seats)| seats.contains(&seat)).collect();
        // A channel the Narrator visits, such as a team's, is no reason to leave the square.
        let own = |(channel, _): &&Spot| channel.line.is_some() || !channel.among.is_empty();
        if let Some(talk) = visits.iter().find(own) {
            return Some(talk.clone());
        }
        let mut rooms = self.side_rooms.iter().filter(|room| room.len() > 1);
        if let Some(room) = rooms.find(|room| room.contains(&seat)) {
            let channel = self.channels.iter().find(|c| c.on && c.rooms.is_some())?;
            return Some((named(channel), room.iter().copied().collect()));
        }
        if self.in_square(seat) {
            return None;
        }
        let mut theirs = self.channels.iter().filter(|c| is_shared(c));
        let channel = theirs.find(|c| c.members.contains(&seat) && !c.writers.is_empty())?;
        Some((named(channel), channel.members.clone()))
    }

    /// Where the Narrator is, if it's somewhere they can go.
    fn visited(&self, goes: &Channel) -> Option<Spot> {
        if !goes.among.is_empty() {
            let seats: BTreeSet<SeatId> = goes.among.iter().copied().collect();
            return self.talks.contains(&seats).then(|| (goes.clone(), seats));
        }
        let channel = self.channel(goes).filter(|c| c.on)?;
        if channel.rooms.is_some() {
            let seat = goes.line.filter(|_| self.overheard)?;
            let mut rooms = self.side_rooms.iter().filter(|room| room.len() > 1);
            let room = rooms.find(|room| room.contains(&seat))?;
            return Some((named(channel), room.iter().copied().collect()));
        }
        if channel.private {
            let seat = goes.line.filter(|seat| channel.members.contains(seat))?;
            return Some((goes.clone(), BTreeSet::from([seat])));
        }
        (goes.line.is_none() && is_shared(channel))
            .then(|| (named(channel), channel.members.clone()))
    }
}

/// Whether no player can talk in the square, as at night, as far as everyone knows.
#[must_use]
pub fn is_square_closed(channels: &[GameChannel]) -> bool {
    let mut open = channels.iter().filter(|c| c.open);
    open.all(|c| c.known_writers.is_empty())
}

/// Whether the square hears someone, as far as everyone knows.
#[must_use]
pub fn is_heard(channels: &[GameChannel], seat: SeatId) -> bool {
    let mut open = channels.iter().filter(|c| c.open);
    open.any(|c| c.known_writers.contains(&seat))
}

/// Whether a channel is shared by some of the players, such as a team's.
const fn is_shared(channel: &GameChannel) -> bool {
    channel.on
        && !channel.open
        && !channel.private
        && channel.rooms.is_none()
        && channel.whispers.is_none()
}

fn named(channel: &GameChannel) -> Channel {
    Channel {
        id: Some(channel.id.clone()),
        ..Channel::default()
    }
}

#[cfg(test)]
mod tests {
    use hushfire_engine::id::Name;
    use hushfire_engine::name;

    use super::*;

    const NIA: PersonId = PersonId(1);
    const ANA: PersonId = PersonId(2);
    const BEN: PersonId = PersonId(3);
    const CAI: PersonId = PersonId(4);
    const DEE: PersonId = PersonId(5);
    const LEE: PersonId = PersonId(6);

    /// Nia runs the game, Ana, Ben, Cai and Dee sit at seats 0 to 3, and Lee waits for one.
    fn people() -> BTreeMap<PersonId, Someone> {
        let sits = |seat| Someone {
            seat: Some(SeatId(seat)),
            ..Someone::default()
        };
        let narrator = Someone {
            narrator: true,
            ..Someone::default()
        };
        BTreeMap::from([
            (NIA, narrator),
            (ANA, sits(0)),
            (BEN, sits(1)),
            (CAI, sits(2)),
            (DEE, sits(3)),
            (LEE, Someone::default()),
        ])
    }

    fn seats(all: &[u16]) -> BTreeSet<SeatId> {
        all.iter().map(|seat| SeatId(*seat)).collect()
    }

    fn channel(id: Name, members: &[u16], writers: &[u16]) -> GameChannel {
        GameChannel {
            id,
            on: true,
            open: false,
            private: false,
            rooms: None,
            whispers: None,
            members: seats(members),
            writers: seats(writers),
            known_writers: seats(writers),
            deaf: BTreeSet::new(),
            anonymous: BTreeSet::new(),
        }
    }

    /// The square, Ana and Ben's team, the dead's, lines to the Narrator, and side rooms.
    fn channels(square: &[u16], team: &[u16], dead: &[u16]) -> Vec<GameChannel> {
        let all = &[0, 1, 2, 3];
        vec![
            GameChannel {
                open: true,
                ..channel(name!("square"), all, square)
            },
            channel(name!("team"), &[0, 1], team),
            channel(name!("dead"), dead, dead),
            GameChannel {
                private: true,
                ..channel(name!("narrator"), all, all)
            },
            GameChannel {
                rooms: Some(seats(square)),
                ..channel(name!("side-rooms"), all, square)
            },
        ]
    }

    /// Who hears each person in private, and where they are.
    fn talking(found: &BTreeMap<PersonId, Where>, who: PersonId) -> Option<Vec<PersonId>> {
        match &found[&who].place.speaks {
            Speaks::Private(with) => Some(with.iter().copied().collect()),
            Speaks::Nowhere | Speaks::Square => None,
        }
    }

    fn game(channels: &[GameChannel]) -> Game<'_> {
        Game {
            channels,
            side_rooms: &[],
            talks: &[],
            overheard: false,
            side_cameras: false,
            pauses: false,
        }
    }

    const fn anyone(_: PersonId, _: PersonId) -> bool {
        true
    }

    fn is_in_square(found: &BTreeMap<PersonId, Where>, who: PersonId) -> bool {
        found[&who].place.speaks == Speaks::Square
    }

    #[test]
    fn everyone_talks_in_the_square_when_theres_no_game() {
        let found = places(&people(), None, anyone);
        assert!(found.keys().all(|who| is_in_square(&found, *who)));
    }

    #[test]
    fn by_day_the_living_talk_in_the_square_and_the_dead_to_each_other() {
        let channels = channels(&[0, 1], &[], &[2, 3]);
        let found = places(&people(), Some(game(&channels)), anyone);
        for who in [NIA, ANA, BEN] {
            assert!(is_in_square(&found, who));
        }
        assert_eq!(talking(&found, CAI), Some(vec![DEE]));
        assert_eq!(talking(&found, DEE), Some(vec![CAI]));
        // Someone with no seat only listens.
        assert_eq!(found[&LEE].place, Place::default());
    }

    #[test]
    fn at_night_a_team_talks_and_everyone_else_is_told_the_same_as_ever() {
        let night = channels(&[], &[0, 1], &[]);
        let found = places(&people(), Some(game(&night)), anyone);
        assert_eq!(talking(&found, ANA), Some(vec![BEN]));
        assert_eq!(found[&CAI], Where::default());
        // Nobody is told whether a player can be heard in the square but by what everyone knows.
        for who in [ANA, BEN, CAI, DEE] {
            assert!(!found[&who].place.in_square);
        }
    }

    fn on_camera(who: &[PersonId]) -> BTreeMap<PersonId, Someone> {
        let mut people = people();
        for one in who {
            let one = people.get_mut(one).unwrap();
            (one.camera, one.camera_in_square) = (true, true);
        }
        people
    }

    #[test]
    fn cameras_sleep_together_while_the_square_is_closed() {
        let people = on_camera(&[NIA, ANA, CAI]);
        let awake = |found: &BTreeMap<PersonId, Where>| -> Vec<PersonId> {
            let seen = found
                .iter()
                .filter(|(_, there)| there.place.camera.is_some());
            seen.map(|(id, _)| *id).collect()
        };
        assert_eq!(awake(&places(&people, None, anyone)), [NIA, ANA, CAI]);
        let day = channels(&[0, 1, 2, 3], &[], &[]);
        assert_eq!(
            awake(&places(&people, Some(game(&day)), anyone)),
            [NIA, ANA, CAI]
        );
        let night = channels(&[], &[0, 1], &[]);
        let found = places(&people, Some(game(&night)), anyone);
        assert_eq!(awake(&found), []);
        // So whoever wakes can talk.
        assert_eq!(talking(&found, ANA), Some(vec![BEN]));
    }

    #[test]
    fn where_a_setup_pauses_cameras_whoever_the_narrator_takes_aside_can_talk() {
        let channels = channels(&[0, 1], &[], &[2, 3]);
        let rooms = vec![vec![SeatId(1), SeatId(2)]];
        let game = Game {
            pauses: true,
            side_rooms: &rooms,
            ..game(&channels)
        };
        let mut people = on_camera(&[NIA, ANA, BEN]);
        let paused = |found: &BTreeMap<PersonId, Where>| {
            let paused = found.values().filter(|there| there.paused).count();
            assert!(
                paused == 0 || paused == found.len(),
                "it's the same for everyone"
            );
            paused > 0
        };
        // Everyone can see who's in a side room or dead, so neither pauses anything.
        let found = places(&people, Some(game), anyone);
        assert!(!paused(&found) && found[&ANA].place.camera.is_some());

        people.get_mut(&NIA).unwrap().goes = Some(Channel {
            id: Some(name!("narrator")),
            line: Some(SeatId(0)),
            ..Channel::default()
        });
        let found = places(&people, Some(game), anyone);
        assert!(paused(&found) && found.values().all(|there| there.place.camera.is_none()));
        assert_eq!(talking(&found, ANA), Some(vec![NIA]));
    }

    #[test]
    fn nobody_talks_in_private_with_someone_the_square_sees() {
        let channels = channels(&[0, 1, 2, 3], &[], &[]);
        let rooms = vec![vec![SeatId(0), SeatId(1)], vec![SeatId(2), SeatId(3)]];
        let game = Game {
            side_rooms: &rooms,
            overheard: true,
            ..game(&channels)
        };
        let mut people = on_camera(&[NIA, ANA]);
        // The Narrator only listens in the other room, so their camera stops nothing.
        people.get_mut(&NIA).unwrap().goes = Some(Channel {
            id: Some(name!("side-rooms")),
            line: Some(SeatId(2)),
            ..Channel::default()
        });
        let found = places(&people, Some(game), anyone);
        for who in [ANA, BEN] {
            assert!(found[&who].text_only && talking(&found, who).is_none());
        }
        assert_eq!(talking(&found, CAI), Some(vec![NIA, DEE]));
        // Ana is still seen, so going there told the square nothing.
        assert!(found[&ANA].place.camera == Some(Film::Square) && found[&ANA].place.in_square);
    }

    #[test]
    fn a_camera_goes_into_a_side_room_only_where_its_let() {
        let channels = channels(&[0, 1, 2, 3], &[], &[]);
        let rooms = vec![vec![SeatId(0), SeatId(1)], vec![SeatId(2)]];
        let talks = [seats(&[0])];
        let on = Game {
            side_rooms: &rooms,
            talks: &talks,
            side_cameras: true,
            ..game(&channels)
        };
        let mut people = on_camera(&[NIA, ANA, CAI]);
        let film = |found: &BTreeMap<PersonId, Where>, who| found[&who].place.camera;
        let found = places(&people, Some(on), anyone);
        assert_eq!(film(&found, ANA), Some(Film::Private));
        assert_eq!(talking(&found, ANA), Some(vec![BEN]));
        // Someone waiting alone in one is still in the square, and so is the Narrator.
        assert_eq!(film(&found, CAI), Some(Film::Square));
        assert_eq!(film(&found, NIA), Some(Film::Square));

        // The Narrator secretly pulls Ana out. The square still doesn't see them, as it would if they'd left the room.
        people.get_mut(&NIA).unwrap().camera = false;
        people.get_mut(&NIA).unwrap().goes = Some(Channel {
            among: vec![SeatId(0)],
            ..Channel::default()
        });
        let found = places(&people, Some(on), anyone);
        assert_eq!(film(&found, ANA), None);
        assert_eq!(talking(&found, ANA), Some(vec![NIA]));

        // Only in side rooms, and never at night.
        for who in people.values_mut() {
            who.camera_in_square = false;
            who.goes = None;
        }
        let found = places(&people, Some(on), anyone);
        assert_eq!(
            (film(&found, ANA), film(&found, CAI)),
            (Some(Film::Private), None)
        );
        let night = super::tests::channels(&[], &[0, 1], &[]);
        let night = Game {
            channels: &night,
            ..on
        };
        let found = places(&people, Some(night), anyone);
        assert!(found.values().all(|there| there.place.camera.is_none()));
    }

    #[test]
    fn the_narrator_pulls_players_aside_and_the_square_isnt_told() {
        let channels = channels(&[0, 1, 2, 3], &[], &[]);
        let mut people = people();
        let before = places(&people, Some(game(&channels)), anyone);
        let line = Channel {
            id: Some(name!("narrator")),
            line: Some(SeatId(2)),
            ..Channel::default()
        };
        people.get_mut(&NIA).unwrap().goes = Some(line.clone());
        let found = places(&people, Some(game(&channels)), anyone);
        assert_eq!(talking(&found, NIA), Some(vec![CAI]));
        assert_eq!(talking(&found, CAI), Some(vec![NIA]));
        assert_eq!(found[&CAI].channel, Some(line));
        for who in [ANA, BEN, DEE, LEE] {
            assert_eq!(found[&who], before[&who]);
        }
        assert!(
            found
                .values()
                .zip(before.values())
                .all(|(a, b)| a.place.in_square == b.place.in_square)
        );

        // Several at once, and only while that talk goes on.
        let both = Channel {
            among: vec![SeatId(0), SeatId(3)],
            ..Channel::default()
        };
        people.get_mut(&NIA).unwrap().goes = Some(both);
        let talks = [seats(&[0, 3])];
        let on = Game {
            talks: &talks,
            ..game(&channels)
        };
        let found = places(&people, Some(on), anyone);
        assert_eq!(talking(&found, ANA), Some(vec![NIA, DEE]));
        assert!(is_in_square(&found, CAI));
        let over = places(&people, Some(game(&channels)), anyone);
        assert!([NIA, ANA, DEE].iter().all(|who| is_in_square(&over, *who)));
    }

    #[test]
    fn a_narrator_hears_a_side_room_no_more_than_they_read_it() {
        let channels = channels(&[0, 1, 2, 3], &[], &[]);
        let mut people = people();
        let rooms = [vec![SeatId(0), SeatId(1)], vec![SeatId(2)]];
        let on = Game {
            side_rooms: &rooms,
            ..game(&channels)
        };
        for id in [name!("side-rooms"), name!("nowhere"), name!("square")] {
            people.get_mut(&NIA).unwrap().goes = Some(Channel {
                id: Some(id),
                ..Channel::default()
            });
            let found = places(&people, Some(on), anyone);
            assert_eq!(talking(&found, ANA), Some(vec![BEN]));
            assert!(is_in_square(&found, NIA));
            // Someone waiting in one alone is still in the square.
            assert!(is_in_square(&found, CAI));
        }
    }

    #[test]
    fn nobody_talks_aloud_where_two_may_not_or_names_are_hidden() {
        let mut night = channels(&[], &[0, 1], &[2, 3]);
        let apart = |a, b| BTreeSet::from([a, b]) != BTreeSet::from([ANA, BEN]);
        let found = places(&people(), Some(game(&night)), apart);
        for who in [ANA, BEN] {
            assert!(found[&who].text_only);
            assert_eq!(found[&who].place.speaks, Speaks::Nowhere);
        }
        assert_eq!(talking(&found, CAI), Some(vec![DEE]));

        night[2].anonymous = seats(&[2]);
        let found = places(&people(), Some(game(&night)), anyone);
        assert!(found[&CAI].text_only && found[&DEE].text_only);
        assert_eq!(talking(&found, ANA), Some(vec![BEN]));
    }

    #[test]
    fn someone_secretly_kept_from_talking_is_the_only_one_told() {
        let mut day = channels(&[0, 1, 2, 3], &[], &[]);
        day[0].writers.remove(&SeatId(1));
        let found = places(&people(), Some(game(&day)), anyone);
        assert_eq!(found[&BEN].place.speaks, Speaks::Nowhere);
        assert!(found[&BEN].place.in_square);
    }

    #[test]
    fn the_narrator_listens_in_a_side_room_only_where_a_setup_lets_them() {
        let channels = channels(&[0, 1, 2, 3], &[], &[]);
        let rooms = [vec![SeatId(0), SeatId(1)], vec![SeatId(2), SeatId(3)]];
        let game = |overheard| Game {
            side_rooms: &rooms,
            overheard,
            ..game(&channels)
        };
        let mut people = people();
        let alone = places(&people, Some(game(true)), anyone);
        let with_dee = Channel {
            id: Some(name!("side-rooms")),
            line: Some(SeatId(3)),
            ..Channel::default()
        };
        people.get_mut(&NIA).unwrap().goes = Some(with_dee.clone());

        let found = places(&people, Some(game(true)), anyone);
        assert_eq!(talking(&found, CAI), Some(vec![NIA, DEE]));
        assert_eq!(found[&NIA].place.speaks, Speaks::Nowhere);
        assert_eq!(found[&NIA].channel, Some(with_dee));
        for who in [ANA, BEN, LEE] {
            assert_eq!(found[&who], alone[&who]);
        }

        assert_eq!(places(&people, Some(game(false)), anyone), alone);
        // Someone the Narrator may not talk to aloud isn't stopped from talking to anyone else.
        let not_nia = |a, b| a != NIA && b != NIA;
        assert_eq!(places(&people, Some(game(true)), not_nia), alone);
    }
}
