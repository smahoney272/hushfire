//! What a phone at a real table is for: the parts of a player's screen the Narrator leaves to it
//! ([table.md section 7](../../../../docs/design/table.md#7-in-person)).
//!
//! The Narrator does the rest by hand. The choice is the same for every phone and public, so nothing a
//! phone goes without says anything about its player. Which prompts are left out goes by what everyone
//! knows, that it's night, and by the kind of prompt, so a decoy goes exactly when a real one does.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::prompt::Prompt;
use super::view::{Line, View};
use crate::engine::Authority;
use crate::event::PlayerEvent;
use crate::id::SeatId;
use crate::layers::Subject;
use crate::projection::Projection;
use crate::visibility::Viewer;

/// Something players' phones can be used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum PhoneUse {
    /// Seeing what they're dealt, and whatever they later learn about themselves.
    Roles,
    /// Choosing what their role does, at night or by day.
    Abilities,
    /// Learning anything else in private, such as what a seer finds out.
    Information,
    /// Nominating, voting, and saying they're ready.
    Voting,
}

impl PhoneUse {
    /// Every use.
    pub const ALL: [Self; 4] = [
        Self::Roles,
        Self::Abilities,
        Self::Information,
        Self::Voting,
    ];

    /// What a prompt is part of.
    fn of(prompt: &Prompt, night: bool) -> Self {
        match prompt.label.as_str() {
            "see-role" => Self::Roles,
            "nominate" | "vote" | "ready" if !night => Self::Voting,
            _ => Self::Abilities,
        }
    }
}

/// What each of a seat's private lessons is part of, in order. The deal lasts until the second phase begins.
fn lessons(seat: SeatId, events: &[PlayerEvent]) -> Vec<PhoneUse> {
    let mut phases = 0;
    let mut lessons = Vec::new();
    for event in events {
        match event {
            PlayerEvent::PhaseEntered { .. } => phases += 1,
            PlayerEvent::Learned { about, .. } => {
                let dealt = phases < 2 || *about == Subject::Seat(seat);
                lessons.push(if dealt {
                    PhoneUse::Roles
                } else {
                    PhoneUse::Information
                });
            }
            _ => {}
        }
    }
    lessons
}

/// Which of the things `seat` has been told its phone shows, as positions in that list.
#[must_use]
pub fn told(authority: &Authority<'_>, seat: SeatId, uses: &BTreeSet<PhoneUse>) -> Vec<usize> {
    let Projection::Seat(own) = authority.project(Viewer::Seat(seat)) else {
        return Vec::new();
    };
    let lessons = lessons(seat, &own.events).into_iter().enumerate();
    lessons
        .filter(|(_, lesson)| uses.contains(lesson))
        .map(|(at, _)| at)
        .collect()
}

/// What `viewer`'s phone shows, and its story: their own screen without the parts phones aren't used for.
/// The public view is never cut.
#[must_use]
pub fn on_phone(
    authority: &Authority<'_>,
    viewer: Viewer,
    uses: &BTreeSet<PhoneUse>,
) -> (View, Vec<Line>) {
    let (mut view, mut story) = (authority.view(viewer), authority.story(viewer));
    let night = view.table.night.is_some();
    let Some(you) = &mut view.you else {
        return (view, story);
    };
    let by_hand: Vec<PhoneUse> = PhoneUse::ALL
        .into_iter()
        .filter(|each| !uses.contains(each))
        .collect();
    if by_hand.is_empty() {
        return (view, story);
    }
    let shown = told(authority, you.seat, uses);
    you.prompts
        .retain(|prompt| uses.contains(&PhoneUse::of(prompt, night)));
    let mut at = 0..;
    you.told
        .retain(|_| at.next().is_some_and(|at| shown.contains(&at)));
    if !(uses.contains(&PhoneUse::Roles) && uses.contains(&PhoneUse::Information)) {
        // A line doesn't say what it's part of. What their phone does show them is with what they know.
        story = authority.story(Viewer::Public);
    }
    you.by_hand = by_hand;
    (view, story)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::PhaseEntry;
    use crate::id::{Fact, Name, PhaseId};
    use crate::screen::prompt::PromptKind;
    use crate::screen::text::Text;
    use crate::value::Value;

    #[test]
    fn a_vote_is_a_vote_only_by_day() {
        let part = |label: &str, night| {
            let kind = PromptKind::one_seat(vec![SeatId(0)]);
            let label = Name::new(label).unwrap();
            PhoneUse::of(
                &Prompt::offered("ask", label, kind, Text::new("ask")),
                night,
            )
        };
        for night in [false, true] {
            assert_eq!(part("see-role", night), PhoneUse::Roles);
            assert_eq!(part("peek", night), PhoneUse::Abilities);
        }
        for label in ["nominate", "vote", "ready"] {
            assert_eq!(part(label, false), PhoneUse::Voting);
            // At night only some are asked, so it goes with the rest of what's done then.
            assert_eq!(part(label, true), PhoneUse::Abilities);
        }
    }

    #[test]
    fn whats_learned_is_the_deal_until_the_second_phase_unless_its_about_themself() {
        let entered = || PlayerEvent::PhaseEntered {
            phase: PhaseId(Name::new("night").unwrap()),
            entry: PhaseEntry::Next,
        };
        let learned = |seat| PlayerEvent::Learned {
            about: Subject::Seat(SeatId(seat)),
            fact: Fact(Name::new("team").unwrap()),
            value: Value::Unit,
        };
        let events = [
            learned(1),
            entered(),
            learned(1),
            entered(),
            learned(1),
            learned(0),
            entered(),
            learned(1),
        ];
        let (deal, later) = (PhoneUse::Roles, PhoneUse::Information);
        assert_eq!(
            lessons(SeatId(0), &events),
            [deal, deal, later, deal, later]
        );
    }
}
