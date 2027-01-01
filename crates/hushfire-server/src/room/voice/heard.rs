//! Whom each person could hear, and when, for the last few minutes
//! ([ADR 0108](../../../../../docs/adr/0108-who-spoke-when.md)).
//!
//! The server never knows who's talking. Someone's own app does, and sends what it heard with a report. This says
//! which of that could be true, so nobody can report hearing somebody they couldn't. It's kept in memory alone.
//!
//! Visibility: it's only read to check a report, against what the reporter themself could hear.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::Route;
use crate::room::protocol::PersonId;
use crate::room::protocol::voice::{Mic, Spoke};

/// How far back someone can say whom they heard, in seconds.
pub const KEPT: u32 = 600;

/// How far what an app says may be from what the server knows, in seconds, for a slow connection.
const SLACK: u32 = 2;

/// The most stretches of talk taken with a report.
const MOST: usize = 500;

/// When someone talked, as whoever reports it heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stretch {
    /// Who.
    pub person: PersonId,
    /// When they started, in seconds since 1970.
    pub from: u32,
    /// When they stopped.
    pub to: u32,
    /// Whether it was in private.
    pub private: bool,
}

/// Whom someone could hear for a while.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Audible {
    since: u32,
    square: BTreeSet<PersonId>,
    private: BTreeSet<PersonId>,
}

/// Whom each person could hear, latest last.
#[derive(Debug, Default)]
pub struct Heard {
    people: BTreeMap<PersonId, VecDeque<Audible>>,
}

impl Heard {
    /// Notes whom everyone can hear from now on.
    pub fn note(&mut self, now: u32, routes: &BTreeMap<PersonId, Route>) {
        let through = |id: &PersonId, mic| routes.get(id).is_some_and(|r| r.mic == mic);
        let only = |from: &BTreeSet<PersonId>, mic| {
            let talking = from.iter().filter(|id| through(id, mic));
            talking.copied().collect::<BTreeSet<_>>()
        };
        for id in routes.keys() {
            self.people.entry(*id).or_default();
        }
        for (id, kept) in &mut self.people {
            let (square, private) = routes.get(id).map_or_default(|route| {
                let square = only(&route.from_square, Mic::Square);
                (square, only(&route.from_private, Mic::Private))
            });
            let same = |last: &Audible| last.square == square && last.private == private;
            if !kept.back().is_some_and(same) {
                kept.push_back(Audible {
                    since: now,
                    square,
                    private,
                });
            }
            // Each lasts until the next, so the last to start before then still counts.
            let oldest = now.saturating_sub(KEPT + SLACK);
            while kept.get(1).is_some_and(|next| next.since < oldest) {
                kept.pop_front();
            }
        }
        self.people.retain(|_, kept| {
            let silent = |a: &Audible| a.square.is_empty() && a.private.is_empty();
            !kept.iter().all(silent)
        });
    }

    /// What someone's app says they heard, kept to what they could have, in the order it happened.
    #[must_use]
    pub fn check(&self, now: u32, listener: PersonId, said: &[Spoke]) -> Vec<Stretch> {
        let Some(kept) = self.people.get(&listener) else {
            return Vec::new();
        };
        let ends = kept.iter().skip(1).map(|next| next.since);
        let spans: Vec<(&Audible, u32)> = kept.iter().zip(ends.chain([now])).collect();
        let mut found = Vec::new();
        let lately = said.iter().filter(|spoke| u32::from(spoke.to) <= KEPT);
        for spoke in lately.take(MOST) {
            let ago = |seconds: u16| now.saturating_sub(u32::from(seconds).min(KEPT));
            let (from, to) = (ago(spoke.from), ago(spoke.to));
            for (span, end) in &spans {
                let start = from.max(span.since.saturating_sub(SLACK));
                let stop = to.min(end.saturating_add(SLACK));
                let private = span.private.contains(&spoke.person);
                if start > stop || !(private || span.square.contains(&spoke.person)) {
                    continue;
                }
                let stretch = Stretch {
                    person: spoke.person,
                    from: start,
                    to: stop,
                    private,
                };
                extend(&mut found, stretch);
            }
        }
        found.sort_by_key(|s| (s.from, s.person));
        found
    }
}

/// Adds a stretch, or lengthens the last if this carries it on.
fn extend(found: &mut Vec<Stretch>, next: Stretch) {
    match found.last_mut() {
        Some(last)
            if last.person == next.person
                && last.private == next.private
                && (last.from..=last.to).contains(&next.from) =>
        {
            last.to = last.to.max(next.to);
        }
        _ => found.push(next),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANA: PersonId = PersonId(1);
    const BEN: PersonId = PersonId(2);
    const CAI: PersonId = PersonId(3);

    fn route(mic: Mic, from_square: &[PersonId], from_private: &[PersonId]) -> Route {
        Route {
            mic,
            square: BTreeSet::new(),
            private: BTreeSet::new(),
            from_square: from_square.iter().copied().collect(),
            from_private: from_private.iter().copied().collect(),
            camera: None,
            from_cameras: BTreeSet::new(),
        }
    }

    const fn spoke(person: PersonId, from: u16, to: u16) -> Spoke {
        Spoke { person, from, to }
    }

    const fn stretch(person: PersonId, from: u32, to: u32, private: bool) -> Stretch {
        Stretch {
            person,
            from,
            to,
            private,
        }
    }

    /// Everyone is in the square from 1000, and Ben and Cai go somewhere private at 1100.
    fn evening() -> Heard {
        let mut heard = Heard::default();
        let day = BTreeMap::from([
            (ANA, route(Mic::Square, &[BEN, CAI], &[])),
            (BEN, route(Mic::Square, &[ANA, CAI], &[])),
            (CAI, route(Mic::Square, &[ANA, BEN], &[])),
        ]);
        heard.note(1000, &day);
        let night = BTreeMap::from([
            (ANA, route(Mic::Off, &[BEN, CAI], &[])),
            (BEN, route(Mic::Private, &[ANA, CAI], &[CAI])),
            (CAI, route(Mic::Private, &[ANA, BEN], &[BEN])),
        ]);
        heard.note(1100, &night);
        heard
    }

    #[test]
    fn what_someone_heard_is_kept_with_whether_it_was_private() {
        let heard = evening();
        let said = [spoke(CAI, 180, 170), spoke(CAI, 50, 40)];
        assert_eq!(
            heard.check(1200, BEN, &said),
            [
                stretch(CAI, 1020, 1030, false),
                stretch(CAI, 1150, 1160, true)
            ]
        );
    }

    #[test]
    fn nobody_can_report_what_they_couldnt_hear() {
        let heard = evening();
        // Ana's app claims to have heard a private talk, someone who isn't there, and herself.
        let said = [
            spoke(CAI, 50, 40),
            spoke(PersonId(9), 180, 170),
            spoke(ANA, 180, 170),
        ];
        assert_eq!(heard.check(1200, ANA, &said), []);
        assert_eq!(heard.check(1200, PersonId(9), &[spoke(ANA, 180, 170)]), []);
        // What was said as they went is kept up to then.
        assert_eq!(
            heard.check(1200, ANA, &[spoke(BEN, 110, 60)]),
            [stretch(BEN, 1090, 1102, false)]
        );
        // One that ends before it starts is nothing.
        assert_eq!(heard.check(1200, BEN, &[spoke(CAI, 40, 50)]), []);
    }

    #[test]
    fn it_lasts_ten_minutes_and_no_longer() {
        let mut heard = evening();
        let gone = BTreeMap::new();
        heard.note(1200, &gone);
        // Someone who's left voice can still report what they heard in it.
        let early = heard.check(1500, BEN, &[spoke(CAI, 350, 340)]);
        assert_eq!(early, [stretch(CAI, 1150, 1160, true)]);
        heard.note(1200 + KEPT + SLACK + 1, &gone);
        assert!(heard.people.is_empty());
    }
}
