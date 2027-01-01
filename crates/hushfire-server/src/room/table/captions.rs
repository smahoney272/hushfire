//! Live captions of voice ([ADR 0169](../../../../../docs/adr/0169-live-captions.md)). Each speaker's own device makes them,
//! and the server passes them on.
//!
//! Visibility: a caption goes only to those who could hear it said, both when it was and now, and who asked for captions.
//! It's never written down, here or in the database. Everyone is told whose devices make captions, and nobody who reads them.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use serde::Serialize;
use tokio::time::Instant;

use super::{Table, TableError, unix_now};
use crate::room::protocol::voice::{Caption, CaptionAsk, CaptionProof, Captions, Mic};
use crate::room::protocol::{Outgoing, PersonId, RoomMessage, Words};
use crate::room::voice::Route;

/// The longest phrase, in characters. A person's app starts another before then.
const LONGEST: usize = 500;

/// Someone's device can send this many at once, and then one each [`PACE`].
const BURST: u32 = 10;
const PACE: Duration = Duration::from_millis(400);

/// How far back a report can show captions, in seconds, as for who was talking.
const LATELY: u32 = 600;

/// The most captions kept with a report.
const MOST_SHOWN: usize = 30;

/// Who makes captions, and who reads them.
#[derive(Debug, Default)]
pub(super) struct Captioning {
    makes: BTreeSet<PersonId>,
    reads: BTreeSet<PersonId>,
    /// Whether someone has said they'd like them.
    wished: bool,
    /// Whom each person in voice can hear now.
    hears: BTreeMap<PersonId, Hears>,
    /// When each person's captions will have been paid for, at one each [`PACE`].
    paid: BTreeMap<PersonId, Instant>,
}

#[derive(Debug)]
struct Hears {
    /// Which track their own microphone goes to.
    mic: Mic,
    square: BTreeSet<PersonId>,
    private: BTreeSet<PersonId>,
}

impl Captioning {
    /// Forgets someone who has left voice.
    pub(super) fn forget(&mut self, person: PersonId) {
        self.makes.remove(&person);
        self.reads.remove(&person);
        self.paid.remove(&person);
    }

    /// Takes in where everyone's voice goes from now on.
    pub(super) fn now(&mut self, routes: &BTreeMap<PersonId, Route>) {
        let hears = |route: &Route| Hears {
            mic: route.mic,
            square: route.from_square.clone(),
            private: route.from_private.clone(),
        };
        self.hears = routes.iter().map(|(id, r)| (*id, hears(r))).collect();
        if routes.is_empty() {
            self.wished = false;
        }
    }

    /// What everyone is told.
    pub(super) fn told(&self) -> Captions {
        Captions {
            made_by: self.makes.iter().copied().collect(),
            wished: self.wished,
        }
    }

    /// Who's sent what someone said on a track, of those who could have had it then.
    fn readers(&self, from: PersonId, mic: Mic, then: &[PersonId]) -> Vec<PersonId> {
        if mic == Mic::Off || self.hears.get(&from).is_none_or(|own| own.mic != mic) {
            return Vec::new();
        }
        let hears = |hears: &Hears| match mic {
            Mic::Square => hears.square.contains(&from),
            Mic::Private => hears.private.contains(&from),
            Mic::Off => false,
        };
        let now = self.reads.iter().filter(|id| then.contains(id));
        now.filter(|id| self.hears.get(id).is_some_and(hears))
            .copied()
            .collect()
    }

    /// Counts one more caption from someone, unless their device has sent too many lately.
    fn spend(&mut self, from: PersonId, now: Instant) -> bool {
        let paid = self.paid.get(&from).map_or(now, |paid| (*paid).max(now));
        if paid - now > PACE * (BURST - 1) {
            return false;
        }
        self.paid.insert(from, paid + PACE);
        true
    }
}

/// A caption kept with a report.
#[derive(Serialize)]
pub(super) struct Said {
    person: PersonId,
    /// What they're called, unless they've left the room.
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    /// When, in seconds since 1970.
    at: u32,
    words: Words,
    /// Whether it was in private.
    private: bool,
}

impl Table {
    /// Does what someone in voice asks of its captions.
    pub(super) fn caption(&mut self, from: PersonId, ask: CaptionAsk) -> Result<(), TableError> {
        let captions = &mut self.voices.captions;
        if !captions.hears.contains_key(&from) {
            return Ok(());
        }
        let mut choose = |on: bool, reads: bool| {
            let who = if reads {
                &mut captions.reads
            } else {
                &mut captions.makes
            };
            if on {
                who.insert(from);
            } else {
                who.remove(&from);
            }
        };
        match ask {
            CaptionAsk::Make(on) => choose(on, false),
            CaptionAsk::Read(on) => choose(on, true),
            CaptionAsk::Wish => captions.wished = true,
            CaptionAsk::Say {
                phrase,
                words,
                over,
                mic,
                to,
            } => {
                let fits = !words.0.trim().is_empty() && words.0.chars().count() <= LONGEST;
                if !fits || !captions.makes.contains(&from) || !captions.spend(from, Instant::now())
                {
                    return Ok(());
                }
                let caption = Caption {
                    person: from,
                    phrase,
                    words,
                    private: mic == Mic::Private,
                    proof: None,
                };
                let readers = captions.readers(from, mic, &to);
                self.pass_caption(&caption, over, &readers)?;
            }
        }
        Ok(())
    }

    /// Sends a caption to each reader, with proof that they were sent it once it's all said.
    fn pass_caption(
        &mut self,
        caption: &Caption,
        over: bool,
        readers: &[PersonId],
    ) -> Result<(), TableError> {
        let at = unix_now();
        for (connection, person) in self.everyone() {
            if !readers.contains(&person) {
                continue;
            }
            let mark = |mark| CaptionProof { at, mark };
            let caption = Caption {
                proof: self.proof(person, at, caption).filter(|_| over).map(mark),
                ..caption.clone()
            };
            self.send(connection, &Outgoing::Room(RoomMessage::Caption(caption)))?;
        }
        Ok(())
    }

    fn proof(&self, to: PersonId, at: u32, caption: &Caption) -> Option<String> {
        let (server, room) = self.voices.server.as_ref()?;
        Some(server.mark(room, to, at, caption))
    }

    /// The captions someone's app shows with a report: those this server sent them lately, and nothing else.
    pub(super) fn captions_shown(&self, to: PersonId, shown: &[Caption]) -> Vec<Said> {
        let oldest = unix_now().saturating_sub(LATELY);
        let genuine = shown.iter().filter_map(|caption| {
            let proof = caption.proof.as_ref()?;
            let ours = self.proof(to, proof.at, caption)? == proof.mark;
            (ours && proof.at >= oldest).then_some((proof.at, caption))
        });
        let name = |id| self.members.iter().find(|m| m.id == id);
        let said = |(at, caption): (u32, &Caption)| Said {
            person: caption.person,
            name: name(caption.person).map(|m| m.intro.name.clone()),
            at,
            words: caption.words.clone(),
            private: caption.private,
        };
        genuine.take(MOST_SHOWN).map(said).collect()
    }
}
