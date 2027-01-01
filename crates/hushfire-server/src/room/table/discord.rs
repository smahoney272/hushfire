//! Talking on Discord at this table ([ADR 0111](../../../../../docs/adr/0111-discord-voice-bot.md)).
//!
//! Visibility: the bot is told who talks on Discord, whether the square is closed, who is in each side room and whom
//! the square hears, all of which everyone at the table knows. It's also told whom the Narrator or a moderator keeps from talking,
//! which Discord then shows; whoever does it is told so first. Nothing else about the game reaches it. Everyone in the
//! room is told the same about it, except that only whoever runs the game is told of limits, and only someone who
//! manages servers is told which.

use std::collections::BTreeMap;

use hushfire_engine::id::SeatId;

use super::{Table, TableError};
use crate::discord::caller::{Ask, Caller, Person, Phase, Told, Using, Wanted};
use crate::discord::{Bot, Snowflake};
use crate::room::protocol::discord::{
    DiscordAsk, DiscordPlace, DiscordRefused, DiscordServers, DiscordTalk,
};
use crate::room::protocol::voice::{VoiceMay, VoicePerson, VoiceRefused};
use crate::room::protocol::{Outgoing, PersonId, RoomMessage};
use crate::room::voice::places::{is_heard, is_square_closed};

/// A room's talk on Discord.
#[derive(Debug, Default)]
pub(super) struct OnDiscord {
    /// Our bot, and what moves this room's people. Without them there's none.
    caller: Option<(Bot, Caller)>,
    /// Where it is now.
    using: Option<Using>,
    /// Whether the last thing the bot tried didn't work.
    failing: bool,
    /// Those the bot moves, and who they are on Discord.
    people: BTreeMap<PersonId, Snowflake>,
}

impl OnDiscord {
    /// Whether the room talks there.
    pub(super) const fn is_on(&self) -> bool {
        self.using.is_some()
    }

    /// The next thing the bot has to say. It never does without one.
    pub(super) async fn next(&mut self) -> Told {
        if let Some((_, caller)) = &mut self.caller
            && let Some(told) = caller.next().await
        {
            return told;
        }
        std::future::pending().await
    }
}

impl Table {
    /// Has our bot move this room's people.
    pub(super) async fn moved_by(&mut self, bot: Option<(Bot, Caller)>) -> Result<(), TableError> {
        // Phones round a table have no use for it.
        if self.relayed.is_none() && bot.is_some() {
            self.discord.caller = bot;
            self.discord.people = self.store.on_discord().await?;
        }
        Ok(())
    }

    /// Does what someone asks about Discord.
    pub(super) async fn on_discord(
        &mut self,
        connection: u64,
        from: PersonId,
        ask: DiscordAsk,
    ) -> Result<(), TableError> {
        if self.discord.caller.is_none() {
            return Ok(());
        }
        let refused = match ask {
            DiscordAsk::Join => self.join_discord(from).await?.err(),
            DiscordAsk::Leave => {
                self.store.set_on_discord(from, false).await?;
                self.discord.people.remove(&from);
                None
            }
            DiscordAsk::Stop if self.is_lead(from) => {
                self.ask_bot(Ask::Stop);
                None
            }
            DiscordAsk::Servers | DiscordAsk::Use { .. } if self.is_lead(from) => {
                match (self.store.discord_of(from).await?, ask) {
                    (None, _) => Some(DiscordRefused::NoDiscord),
                    (
                        Some(member),
                        DiscordAsk::Use {
                            server: guild,
                            players_only,
                        },
                    ) => {
                        self.ask_bot(Ask::Use {
                            who: from,
                            member,
                            guild,
                            players_only,
                        });
                        None
                    }
                    (Some(member), _) => {
                        self.ask_bot(Ask::Servers { who: from, member });
                        None
                    }
                }
            }
            _ => None,
        };
        if let Some(reason) = refused {
            let refused = RoomMessage::DiscordRefused { reason };
            self.send(connection, &Outgoing::Room(refused))?;
        }
        Ok(())
    }

    fn ask_bot(&self, ask: Ask) {
        if let Some((_, caller)) = &self.discord.caller {
            caller.ask(ask);
        }
    }

    /// Has the bot move someone, if they may use voice here and have said who they are on Discord.
    async fn join_discord(
        &mut self,
        person: PersonId,
    ) -> Result<Result<(), DiscordRefused>, TableError> {
        if let Some(refused) = self.kept_from_voice(person).await? {
            return Ok(Err(match refused {
                VoiceRefused::NewAccount => DiscordRefused::NewAccount,
                VoiceRefused::TakenAway => DiscordRefused::TakenAway,
                _ => DiscordRefused::NotAllowed,
            }));
        }
        let Some(member) = self.store.discord_of(person).await? else {
            return Ok(Err(DiscordRefused::NoDiscord));
        };
        self.store.set_on_discord(person, true).await?;
        self.discord.people.insert(person, member);
        Ok(Ok(()))
    }

    /// Takes in what the bot says.
    pub(super) fn heard_from_discord(&mut self, told: Told) -> Result<(), TableError> {
        match told {
            Told::Works(works) => self.discord.failing = !works,
            Told::Using(using) => {
                if self.discord.is_on() != using.is_some() {
                    self.put_everyone_out_of_voice();
                }
                self.discord.using = using;
            }
            Told::Servers { who, servers } => {
                let Some((bot, _)) = &self.discord.caller else {
                    return Ok(());
                };
                let invite = bot.invite();
                let told = RoomMessage::DiscordServers(DiscordServers { servers, invite });
                let theirs = self.everyone().into_iter().filter(|(_, p)| *p == who);
                for (connection, _) in theirs {
                    self.send(connection, &Outgoing::Room(told.clone()))?;
                }
            }
        }
        Ok(())
    }

    /// Those who talk on Discord, whoever runs the game first and then by seat.
    fn discord_people(&self) -> Vec<(PersonId, Snowflake)> {
        let mut people: Vec<_> = self
            .members
            .iter()
            .filter(|m| !self.is_out(m.id) && !self.is_watching(m.id))
            // Someone only kept from talking stays, since everyone sees who the bot moves and mustn't learn of it.
            .filter(|m| self.voice_may(m.id) != VoiceMay::Nothing)
            .filter_map(|m| {
                let member = self.discord.people.get(&m.id)?.clone();
                Some(((self.seat_held(m.id), m.id), member))
            })
            .collect();
        people.sort_by_key(|(place, _)| *place);
        people
            .into_iter()
            .map(|((_, person), member)| (person, member))
            .collect()
    }

    /// Where the bot should have everyone, by what everyone at the table knows.
    fn wanted_on_discord(
        &mut self,
        people: &[(PersonId, Snowflake)],
    ) -> Result<Wanted, TableError> {
        let playing = self.playing.as_ref().filter(|p| !p.ended);
        let channels = match playing {
            Some(playing) => Some(self.talk.of_game(playing)?.to_vec()),
            None => None,
        };
        let rooms = self.rooms_aloud(people);
        let person = |(id, member): &(PersonId, Snowflake)| {
            let seat = self.seat_held(*id);
            let heard = match (&channels, seat) {
                (Some(channels), Some(seat)) => is_heard(channels, seat),
                _ => true,
            };
            Person {
                member: member.clone(),
                room: rooms.get(id).copied(),
                silent: !heard || self.voice_may(*id) != VoiceMay::Talk,
            }
        };
        Ok(Wanted {
            people: people.iter().map(person).collect(),
            phase: match &channels {
                None => Phase::None,
                Some(channels) if is_square_closed(channels) => Phase::Night,
                Some(_) => Phase::Day,
            },
        })
    }

    /// Who's in a side room where people talk aloud on Discord, and its number. That's one where there are at least two, all of
    /// them talk on Discord, and any two may talk aloud in private. In the others they write.
    fn rooms_aloud(&self, people: &[(PersonId, Snowflake)]) -> BTreeMap<PersonId, u16> {
        let may = self.may_whisper();
        let there = |seat: &SeatId| {
            let person = self.sitting(*seat)?;
            let talks = people.iter().any(|(id, _)| *id == person)
                && self.voice_may(person) == VoiceMay::Talk;
            talks.then_some(person)
        };
        let mut found = BTreeMap::new();
        for (number, seats) in self.talk.side.now.numbered() {
            let Some(inside) = seats.iter().map(there).collect::<Option<Vec<_>>>() else {
                continue;
            };
            let mut pairs = inside
                .iter()
                .flat_map(|a| inside.iter().map(move |b| (*a, *b)));
            if inside.len() > 1 && pairs.all(|(a, b)| a == b || may(a, b)) {
                found.extend(inside.into_iter().map(|person| (person, number)));
            }
        }
        found
    }

    fn talks_as(&self, id: PersonId) -> Option<VoicePerson> {
        let member = self.members.iter().find(|m| m.id == id)?;
        Some(VoicePerson {
            id,
            name: member.intro.name.clone(),
            seat: self.seat_held(id),
        })
    }

    /// Tells the bot where everyone should be, and everyone about it if that's changed.
    pub(super) fn tell_discord(&mut self) -> Result<(), TableError> {
        if self.discord.caller.is_none() {
            return Ok(());
        }
        let people = self.discord_people();
        let wanted = self.wanted_on_discord(&people)?;
        let night = wanted.phase == Phase::Night;
        if let Some((_, caller)) = &self.discord.caller {
            caller.want(wanted);
        }
        let place = self.discord.using.as_ref().map(|using| DiscordPlace {
            server: using.server.name.clone(),
            link: if night { &using.night } else { &using.square }.clone(),
            night,
        });
        let now = DiscordTalk {
            people: if place.is_some() {
                people
                    .iter()
                    .filter_map(|(id, _)| self.talks_as(*id))
                    .collect()
            } else {
                Vec::new()
            },
            place,
            failing: self.discord.failing,
            limits: Vec::new(),
        };
        let limits = self.voice_limits();
        for (connection, person) in self.everyone() {
            if self.is_watching(person) {
                continue;
            }
            let mut now = now.clone();
            if now.place.is_some() && self.is_narrator(person) {
                now.limits.clone_from(&limits);
            }
            let Some(open) = self.connections.get_mut(&connection) else {
                continue;
            };
            if open.discord.as_ref() == Some(&now) {
                continue;
            }
            open.discord = Some(now.clone());
            self.send(connection, &Outgoing::Room(RoomMessage::Discord(now)))?;
        }
        Ok(())
    }
}
