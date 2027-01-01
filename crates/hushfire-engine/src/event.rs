//! Events: the facts the engine produces, each with its visibility.
//!
//! The core event types are the generic ones from the three layers
//! ([ADR 0010](../../../docs/adr/0010-three-layers.md)). Modules publish their own events through
//! [`Event::Module`], declaring the visibility of each.

use serde::{Deserialize, Serialize};

use crate::deadline::DeadlineChange;
use crate::deciding::Decider;
use crate::id::{BatchIndex, DeadlineId, Fact, ModuleId, Name, PhaseId, SeatId};
use crate::layers::{Look, Subject};
use crate::timing::Timing;
use crate::value::Value;
use crate::visibility::{Viewer, Visibility};

/// An outcome the engine produced and the log records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Event {
    /// The game moved into a phase. Public.
    PhaseEntered {
        /// The new phase.
        phase: PhaseId,
        /// How it was entered.
        entry: PhaseEntry,
    },
    /// The game ended. Public.
    GameEnded,
    /// The finished game was opened up: from now on everyone sees how it really went. Public
    /// ([ADR 0079](../../../docs/adr/0079-the-end-of-game-reveal.md)).
    Revealed,
    /// A fact in the truth layer changed. Truth viewers only.
    TruthSet {
        /// What the fact is about.
        subject: Subject,
        /// Which fact.
        fact: Fact,
        /// Its new value.
        value: Value,
    },
    /// How a seat appears to abilities changed, such as "registers as" a team. Truth viewers
    /// only.
    AppearanceSet {
        /// The seat whose appearance changed.
        seat: SeatId,
        /// Which fact it appears differently on.
        fact: Fact,
        /// What it appears as, or `None` to appear as it truly is again.
        appears_as: Option<Value>,
    },
    /// A seat was told something privately. Visible to that seat, which sees only what it was
    /// shown, and to truth viewers, who see the whole [`Look`].
    Told {
        /// Who was told.
        seat: SeatId,
        /// What it's about.
        about: Subject,
        /// Which fact.
        fact: Fact,
        /// The true answer, the shown answer and who chose it.
        look: Look,
    },
    /// Something was announced to everyone. Public.
    Announced {
        /// What it's about.
        about: Subject,
        /// Which fact.
        fact: Fact,
        /// The announced value.
        value: Value,
    },
    /// A module's own event.
    Module {
        /// The module that published it.
        module: ModuleId,
        /// The event's name, declared by the module.
        name: Name,
        /// The event's data.
        data: Value,
        /// Who may see it, matching the module's declaration.
        visibility: Visibility,
    },
    /// A module changed one of its deadlines ([`deadline`](crate::deadline)). Public.
    Deadline {
        /// The module the deadline belongs to.
        module: ModuleId,
        /// Which deadline.
        deadline: DeadlineId,
        /// What changed.
        change: DeadlineChange,
    },
    /// The batches from `to` onwards were replaced by a correction. Truth viewers only: the
    /// Narrator decides what to tell the table.
    Rewound {
        /// The first replaced batch.
        to: BatchIndex,
    },
    /// A chain of reactions hit the engine's fixed limit and was stopped. Truth viewers only,
    /// because telling players could reveal roles ([ADR 0007](../../../docs/adr/0007-ability-language.md)).
    ChainStopped,
    /// The game was paused, with every timer.
    Paused {
        /// Why, such as `narrator-away`.
        why: Name,
    },
    /// The game carried on from where it was paused.
    Resumed,
    /// How a phase is timed changed, from the next time its timer is set. Public, because everyone
    /// sees timers ([ADR 0073](../../../docs/adr/0073-changing-timers.md)).
    TimingSet {
        /// The phase.
        phase: PhaseId,
        /// How it's timed now.
        timing: Timing,
    },
    /// A player has longer to answer from now on. Only they see it, because needing it is nobody
    /// else's business ([ADR 0076](../../../docs/adr/0076-extra-time-for-a-player.md)).
    ExtraTimeSet {
        /// The player.
        seat: SeatId,
        /// How much longer, in percent, or 0 for no longer than anyone.
        percent: u16,
    },
    /// Who decides what an ability tells players changed. Only the Narrator sees it, because it
    /// would say that the ability may be failing
    /// ([ADR 0085](../../../docs/adr/0085-changing-who-decides.md)).
    DeciderSet {
        /// The ability.
        ability: Name,
        /// Who decides now.
        by: Decider,
    },
    /// A seat joined the game mid-way, such as a traveller. Public: everyone sees who sits
    /// where ([ADR 0033](../../../docs/adr/0033-seats-join-leave-and-move.md)).
    SeatJoined {
        /// The new seat, numbered after every seat the game has had.
        seat: SeatId,
        /// The seat it sits after, going clockwise, or `None` to sit first.
        after: Option<SeatId>,
    },
    /// A seat left the game. Public. Its number is never used again.
    SeatLeft {
        /// The seat.
        seat: SeatId,
    },
    /// A seat moved to another place at the table. Public.
    SeatMoved {
        /// The seat.
        seat: SeatId,
        /// The seat it now sits after, going clockwise, or `None` to sit first.
        after: Option<SeatId>,
    },
}

impl Event {
    /// Who may see this event. Every event type declares it here.
    #[must_use]
    pub fn visibility(&self) -> Visibility {
        match self {
            Self::PhaseEntered { .. }
            | Self::GameEnded
            | Self::Revealed
            | Self::Announced { .. }
            | Self::Deadline { .. }
            | Self::SeatJoined { .. }
            | Self::SeatLeft { .. }
            | Self::SeatMoved { .. }
            | Self::Paused { .. }
            | Self::TimingSet { .. }
            | Self::Resumed => Visibility::Public,
            Self::TruthSet { .. }
            | Self::AppearanceSet { .. }
            | Self::Rewound { .. }
            | Self::DeciderSet { .. }
            | Self::ChainStopped => Visibility::TruthOnly,
            Self::Told { seat, .. } | Self::ExtraTimeSet { seat, .. } => Visibility::seat(*seat),
            Self::Module { visibility, .. } => visibility.clone(),
        }
    }

    /// What `viewer` sees of this event, or `None` if they can't see it at all.
    ///
    /// Truth viewers get the whole event from the log, so this is for everyone else. A seat that
    /// was [`Told`](Event::Told) something sees only the shown value, never the true one or who
    /// chose it.
    #[must_use]
    pub fn project(&self, viewer: Viewer) -> Option<PlayerEvent> {
        if viewer == Viewer::Truth || !self.visibility().allows(viewer) {
            return None;
        }
        match self {
            Self::PhaseEntered { phase, entry } => Some(PlayerEvent::PhaseEntered {
                phase: phase.clone(),
                entry: *entry,
            }),
            Self::GameEnded => Some(PlayerEvent::GameEnded),
            Self::Revealed => Some(PlayerEvent::Revealed),
            Self::Told {
                about, fact, look, ..
            } => Some(PlayerEvent::Learned {
                about: *about,
                fact: fact.clone(),
                value: look.shown.clone(),
            }),
            Self::Announced { about, fact, value } => Some(PlayerEvent::Announced {
                about: *about,
                fact: fact.clone(),
                value: value.clone(),
            }),
            Self::Module {
                module, name, data, ..
            } => Some(PlayerEvent::Module {
                module: module.clone(),
                name: name.clone(),
                data: data.clone(),
            }),
            Self::Deadline {
                module,
                deadline,
                change,
            } => Some(PlayerEvent::Deadline {
                module: module.clone(),
                deadline: deadline.clone(),
                change: *change,
            }),
            Self::SeatJoined { seat, after } => Some(PlayerEvent::SeatJoined {
                seat: *seat,
                after: *after,
            }),
            Self::Paused { why } => Some(PlayerEvent::Paused { why: why.clone() }),
            Self::Resumed => Some(PlayerEvent::Resumed),
            Self::TimingSet { phase, timing } => Some(PlayerEvent::TimingSet {
                phase: phase.clone(),
                timing: *timing,
            }),
            Self::ExtraTimeSet { percent, .. } => {
                Some(PlayerEvent::ExtraTimeSet { percent: *percent })
            }
            Self::SeatLeft { seat } => Some(PlayerEvent::SeatLeft { seat: *seat }),
            Self::SeatMoved { seat, after } => Some(PlayerEvent::SeatMoved {
                seat: *seat,
                after: *after,
            }),
            Self::TruthSet { .. }
            | Self::AppearanceSet { .. }
            | Self::Rewound { .. }
            | Self::DeciderSet { .. }
            | Self::ChainStopped => None,
        }
    }
}

/// How a phase was entered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PhaseEntry {
    /// The game's first phase, or the next phase after one ended.
    Next,
    /// It interrupts the current phase, which resumes when the interruption ends.
    Interrupt,
    /// It's the interrupted phase, resuming.
    Resume,
}

/// An event as a player or the public sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlayerEvent {
    /// The game moved into a phase.
    PhaseEntered {
        /// The new phase.
        phase: PhaseId,
        /// How it was entered.
        entry: PhaseEntry,
    },
    /// The game ended.
    GameEnded,
    /// Everyone sees how the finished game really went.
    Revealed,
    /// This seat learned something privately.
    Learned {
        /// What it's about.
        about: Subject,
        /// Which fact.
        fact: Fact,
        /// What they were shown.
        value: Value,
    },
    /// Something was announced to everyone.
    Announced {
        /// What it's about.
        about: Subject,
        /// Which fact.
        fact: Fact,
        /// The announced value.
        value: Value,
    },
    /// A module's own event.
    Module {
        /// The module that published it.
        module: ModuleId,
        /// The event's name.
        name: Name,
        /// The event's data.
        data: Value,
    },
    /// A deadline changed.
    Deadline {
        /// The module the deadline belongs to.
        module: ModuleId,
        /// Which deadline.
        deadline: DeadlineId,
        /// What changed.
        change: DeadlineChange,
    },
    /// The game was paused.
    Paused {
        /// Why, such as `narrator-away`.
        why: Name,
    },
    /// The game carried on from where it was paused.
    Resumed,
    /// How a phase is timed changed.
    TimingSet {
        /// The phase.
        phase: PhaseId,
        /// How it's timed now.
        timing: Timing,
    },
    /// You have longer to answer from now on.
    ExtraTimeSet {
        /// How much longer, in percent, or 0 for no longer than anyone.
        percent: u16,
    },
    /// A seat joined the game.
    SeatJoined {
        /// The new seat.
        seat: SeatId,
        /// The seat it sits after, or `None` to sit first.
        after: Option<SeatId>,
    },
    /// A seat left the game.
    SeatLeft {
        /// The seat.
        seat: SeatId,
    },
    /// A seat moved to another place at the table.
    SeatMoved {
        /// The seat.
        seat: SeatId,
        /// The seat it now sits after, or `None` to sit first.
        after: Option<SeatId>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layers::Chooser;
    use crate::name;

    const A: SeatId = SeatId(0);
    const B: SeatId = SeatId(1);

    fn fact() -> Fact {
        Fact(name!("team"))
    }

    fn every_event() -> Vec<Event> {
        vec![
            Event::PhaseEntered {
                phase: PhaseId(name!("night")),
                entry: PhaseEntry::Next,
            },
            Event::GameEnded,
            Event::Revealed,
            Event::TruthSet {
                subject: Subject::Seat(A),
                fact: fact(),
                value: Value::Name(name!("hidden")),
            },
            Event::AppearanceSet {
                seat: A,
                fact: fact(),
                appears_as: Some(Value::Name(name!("open"))),
            },
            Event::Told {
                seat: A,
                about: Subject::Seat(B),
                fact: fact(),
                look: Look {
                    truth: Value::Name(name!("hidden")),
                    shown: Value::Name(name!("open")),
                    chosen_by: Chooser::Facilitator,
                },
            },
            Event::Announced {
                about: Subject::Seat(B),
                fact: fact(),
                value: Value::Bool(true),
            },
            Event::Module {
                module: ModuleId(name!("m")),
                name: name!("chose"),
                data: Value::Unit,
                visibility: Visibility::seat(B),
            },
            Event::Deadline {
                module: ModuleId(name!("m")),
                deadline: DeadlineId(name!("d")),
                change: DeadlineChange::Set { seconds: 30 },
            },
            Event::Rewound { to: BatchIndex(0) },
            Event::ChainStopped,
            Event::Paused {
                why: name!("narrator-away"),
            },
            Event::Resumed,
            Event::SeatJoined {
                seat: SeatId(2),
                after: Some(A),
            },
            Event::SeatLeft { seat: B },
            Event::SeatMoved {
                seat: A,
                after: Some(B),
            },
        ]
    }

    /// The visibility table for every core event type, for each kind of viewer.
    #[test]
    fn who_sees_each_event_type() {
        let viewers = [
            Viewer::Seat(A),
            Viewer::Seat(B),
            Viewer::Public,
            Viewer::Truth,
        ];
        let table: Vec<(String, Vec<bool>)> = every_event()
            .iter()
            .map(|e| {
                let json = serde_json::to_value(e).unwrap();
                let kind = match &json {
                    serde_json::Value::String(s) => s.clone(),
                    serde_json::Value::Object(m) => m.keys().next().unwrap().clone(),
                    _ => unreachable!(),
                };
                (
                    kind,
                    viewers.iter().map(|v| e.visibility().allows(*v)).collect(),
                )
            })
            .collect();
        insta::assert_debug_snapshot!(table);
    }

    #[test]
    fn projection_agrees_with_visibility() {
        for event in every_event() {
            for viewer in [Viewer::Seat(A), Viewer::Seat(B), Viewer::Public] {
                let projected = event.project(viewer);
                if !event.visibility().allows(viewer) {
                    assert_eq!(projected, None, "{event:?} leaked to {viewer:?}");
                }
            }
            assert_eq!(event.project(Viewer::Truth), None, "truth reads the log");
        }
    }

    #[test]
    fn a_told_seat_sees_only_the_shown_value() {
        let told = &every_event()[5];
        let seen = told.project(Viewer::Seat(A)).unwrap();
        assert_eq!(
            seen,
            PlayerEvent::Learned {
                about: Subject::Seat(B),
                fact: fact(),
                value: Value::Name(name!("open")),
            }
        );
        let json = serde_json::to_string(&seen).unwrap();
        assert!(!json.contains("hidden"), "true value leaked: {json}");
        assert!(!json.contains("facilitator"), "chooser leaked: {json}");
    }
}
