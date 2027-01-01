//! The Narrator's notes: free-form words for whatever nothing else records.
//!
//! In every phase it runs, the Narrator is offered a `write` prompt for the game and one for each
//! player, for what that player seems to suspect or believe. The words are kept outside
//! the log by the authority ([ADR 0025](../../../docs/adr/0025-free-text-in-prompts.md)), and the
//! note names them by reference. A note is the Narrator's alone: it's in their story log and
//! nobody else's.
//!
//! # Settings
//!
//! None.
//!
//! # Commands
//!
//! The Narrator sends `note` with a stored text, or `{about, words}` for a note about a seat.

use std::collections::BTreeMap;

use hushfire_engine::event::Event;
use hushfire_engine::id::{Fact, ModuleId, Name, PhaseId};
use hushfire_engine::input::{Actor, Command};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{EventDecl, Module, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::projection::PublicView;
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{NarratorParts, story};
use hushfire_engine::screen::prompt::{Args, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use crate::day::game_fact;

/// The notes module's identifier.
pub const NOTES: ModuleId = ModuleId(name!("notes"));

/// The Narrator wrote a note. Truth viewers only. Data: `{words}`, a stored text, with `about`, a
/// seat, if it's about a player.
pub const NOTED: Name = name!("noted");

/// The command that writes a note.
pub const NOTE: Name = name!("note");

/// The label of the prompt for a note about a player. Its words name them as `player`.
pub const NOTE_ABOUT: Name = name!("note-about");

/// The line in the Narrator's story for a note about a player.
const NOTED_ABOUT: Name = name!("noted-about");

const WORDS: Name = name!("words");
const ABOUT: Name = name!("about");

/// How many notes have been written. A game fact the Narrator isn't shown: it only tells one
/// note's prompt from the next.
const WRITTEN: Fact = Fact(name!("notes-written"));

/// The most characters in one note.
pub const MOST: u32 = 500;

/// The Narrator's notes.
#[derive(Debug, Clone, Copy, Default)]
pub struct Notes;

fn written(state: &GameState) -> i64 {
    game_fact(state, &WRITTEN).as_int().unwrap_or(0)
}

impl Module for Notes {
    fn id(&self) -> ModuleId {
        NOTES
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![EventDecl::new(NOTED, VisibilityClass::TruthOnly)]
    }

    fn check_settings(&self, _phase: &PhaseId, settings: &Value) -> Result<(), String> {
        match settings {
            Value::Unit => Ok(()),
            _ => Err("the notes module has no settings".to_owned()),
        }
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        _rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        if command.action != NOTE {
            return Err(Refusal(name!("unknown-action")));
        }
        if command.actor != Actor::Facilitator {
            return Err(Refusal(name!("not-allowed")));
        }
        let data = match &command.args {
            words @ Value::Text(_) => BTreeMap::from([(WORDS, words.clone())]),
            Value::Map(given) => match (given.len(), given.get(&WORDS), given.get(&ABOUT)) {
                (2, Some(Value::Text(_)), Some(Value::Seat(seat))) if ctx.state.has_seat(*seat) => {
                    given.clone()
                }
                _ => return Err(Refusal(name!("bad-answer"))),
            },
            _ => return Err(Refusal(name!("bad-answer"))),
        };
        Ok(vec![
            Event::Module {
                module: NOTES,
                name: NOTED,
                data: Value::Map(data),
                visibility: Visibility::TruthOnly,
            },
            Event::TruthSet {
                subject: Subject::Game,
                fact: WRITTEN,
                value: Value::Int(written(ctx.state).saturating_add(1)),
            },
        ])
    }

    fn narrator(&self, state: &GameState, view: &PublicView, _settings: &Value) -> NarratorParts {
        // A new prompt for each note, so the box is empty again once one is written.
        let next = written(state).saturating_add(1);
        let kind = PromptKind::Write { most: MOST };
        let game = Offer {
            prompt: Prompt::offered(
                format!("note-{next}"),
                NOTE,
                kind.clone(),
                Text::new("note"),
            ),
            reply: Reply::new(NOTE, Args::Answer),
        };
        let about = view.seats.iter().map(|seat| Offer {
            prompt: Prompt::offered(
                format!("note-{next}-{}", seat.0),
                NOTE_ABOUT,
                kind.clone(),
                Text::new("note-about").with(name!("player"), &Value::Seat(*seat)),
            ),
            reply: Reply::new(
                NOTE,
                Args::Under(WORDS, BTreeMap::from([(ABOUT, Value::Seat(*seat))])),
            ),
        });
        NarratorParts {
            offers: std::iter::once(game).chain(about).collect(),
            ..NarratorParts::default()
        }
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        let about = matches!(data, Value::Map(data) if data.contains_key(&ABOUT));
        let key = if about { &NOTED_ABOUT } else { name };
        (*name == NOTED).then(|| story(key, data))
    }

    fn working_facts(&self) -> Vec<Fact> {
        vec![WRITTEN]
    }
}

#[cfg(test)]
mod tests {
    use hushfire_engine::engine::{Authority, Game};
    use hushfire_engine::id::{AuthorityEpoch, FreeTextRef, SeatId};
    use hushfire_engine::input::Input;
    use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
    use hushfire_engine::rng::Seed;
    use hushfire_engine::screen::check;
    use hushfire_engine::screen::message::PromptAnswer;
    use hushfire_engine::screen::prompt::{Answer, PromptId};
    use hushfire_engine::screen::text::Detail;
    use hushfire_engine::visibility::Viewer;

    use super::*;

    const TALK: PhaseId = PhaseId(name!("talk"));

    fn game() -> Game {
        let plan = PhasePlan {
            start: TALK,
            phases: vec![Phase {
                id: TALK,
                modules: vec![ModuleUse {
                    module: NOTES,
                    settings: Value::Unit,
                }],
                exits: vec![Exit {
                    when: Trigger::Advance,
                    to: Transition::End,
                }],
            }],
        };
        Game::new(plan, vec![Box::new(Notes)], 3).unwrap()
    }

    fn started(game: &Game) -> Authority<'_> {
        let mut authority = Authority::new(game, Seed::from_u64(7), AuthorityEpoch(0), None);
        let start = PromptAnswer {
            prompt: PromptId("start".to_owned()),
            for_seat: None,
            answer: Answer::Acknowledge,
        };
        authority.answer(Viewer::Truth, &start).unwrap();
        authority
    }

    fn note(by: Actor, args: Value) -> Input {
        Input::Command(Command {
            actor: by,
            module: NOTES,
            action: NOTE,
            args,
        })
    }

    fn note_prompts(authority: &Authority<'_>, viewer: Viewer) -> Vec<String> {
        let view = authority.view(viewer);
        let mut prompts: Vec<&Prompt> = view.narrator.iter().flat_map(|n| &n.prompts).collect();
        prompts.extend(view.you.iter().flat_map(|you| &you.prompts));
        prompts
            .into_iter()
            .filter(|p| p.label == NOTE)
            .map(|p| p.id.0.clone())
            .collect()
    }

    #[test]
    fn only_the_narrator_is_offered_a_note() {
        let game = game();
        let authority = started(&game);
        assert_eq!(note_prompts(&authority, Viewer::Truth), vec!["note-1"]);
        for viewer in [
            Viewer::Public,
            Viewer::Seat(SeatId(0)),
            Viewer::Seat(SeatId(2)),
        ] {
            assert_eq!(note_prompts(&authority, viewer), Vec::<String>::new());
        }
        assert_eq!(check::problems(&authority), Vec::<String>::new());
    }

    #[test]
    fn a_note_about_a_player_is_offered_for_each_and_is_the_narrators_alone() {
        let game = game();
        let mut authority = started(&game);
        let view = authority.view(Viewer::Truth);
        let offered: Vec<_> = view
            .narrator
            .unwrap()
            .prompts
            .into_iter()
            .filter(|p| p.label == NOTE_ABOUT)
            .collect();
        let about: Vec<_> = offered
            .iter()
            .map(|p| p.wording.details.get(&name!("player")).cloned())
            .collect();
        let seats = [0, 1, 2].map(|n| Some(Detail::Seat(SeatId(n))));
        assert_eq!(about, seats);
        let before: Vec<usize> = check::viewers(&authority)
            .into_iter()
            .map(|v| authority.story(v).len())
            .collect();

        let written = PromptAnswer {
            prompt: offered[1].id.clone(),
            for_seat: None,
            answer: Answer::Text("Trusts nobody".to_owned()),
        };
        let kept = Some(FreeTextRef(9));
        let input = game
            .respond_keeping(
                authority.log(),
                authority.state(),
                Viewer::Truth,
                &written,
                kept,
            )
            .unwrap();
        authority.submit(input).unwrap();

        for (viewer, before) in check::viewers(&authority).into_iter().zip(before) {
            let story = authority.story(viewer);
            let added: Vec<_> = story.get(before..).unwrap().iter().collect();
            if viewer == Viewer::Truth {
                assert_eq!(added.len(), 1);
                assert_eq!(added[0].text.key, "noted-about");
                assert_eq!(
                    added[0].text.details.get(&name!("about")),
                    Some(&Detail::Seat(SeatId(1)))
                );
            } else {
                // Not even the player it's about is told there is one.
                assert!(added.is_empty(), "{viewer:?} saw {added:?}");
                let view = authority.view(viewer);
                let shown = serde_json::to_string(&view).unwrap();
                assert!(!shown.contains("note"), "{viewer:?}: {shown}");
            }
        }
        assert_eq!(check::problems(&authority), Vec::<String>::new());
    }

    #[test]
    fn a_note_is_about_a_seat_in_the_game() {
        let game = game();
        let mut authority = started(&game);
        let about = |seat: Value| {
            Value::Map(BTreeMap::from([
                (name!("about"), seat),
                (name!("words"), Value::Text(FreeTextRef(1))),
            ]))
        };
        for wrong in [Value::Seat(SeatId(7)), Value::Unit] {
            let refused = authority
                .submit(note(Actor::Facilitator, about(wrong)))
                .unwrap_err();
            assert_eq!(refused.reason().to_string(), "bad-answer");
        }
        authority
            .submit(note(Actor::Facilitator, about(Value::Seat(SeatId(2)))))
            .unwrap();
    }

    #[test]
    fn a_note_is_in_the_narrators_story_and_nobody_elses() {
        let game = game();
        let mut authority = started(&game);
        let before: Vec<usize> = check::viewers(&authority)
            .into_iter()
            .map(|v| authority.story(v).len())
            .collect();

        authority
            .submit(note(Actor::Facilitator, Value::Text(FreeTextRef(9))))
            .unwrap();

        for (viewer, before) in check::viewers(&authority).into_iter().zip(before) {
            let story = authority.story(viewer);
            let added: Vec<_> = story.get(before..).unwrap().iter().collect();
            if viewer == Viewer::Truth {
                assert_eq!(added.len(), 1);
                assert_eq!(added[0].text.key, "noted");
                assert_eq!(
                    added[0].text.details.get(&name!("words")),
                    Some(&Detail::FreeText("9".to_owned()))
                );
            } else {
                assert!(added.is_empty(), "{viewer:?} saw {added:?}");
            }
        }
        // The next note starts afresh, and the count behind it isn't shown as a fact.
        assert_eq!(note_prompts(&authority, Viewer::Truth), vec!["note-2"]);
        let narrator = authority.view(Viewer::Truth).narrator.unwrap();
        assert!(narrator.seats.iter().all(|s| s.facts.is_empty()));
        assert_eq!(check::problems(&authority), Vec::<String>::new());
    }

    #[test]
    fn only_the_narrator_writes_notes_and_only_in_stored_words() {
        let game = game();
        let mut authority = started(&game);
        let refused = |authority: &mut Authority<'_>, input| {
            authority.submit(input).unwrap_err().reason().to_string()
        };
        assert_eq!(
            refused(
                &mut authority,
                note(Actor::Seat(SeatId(1)), Value::Text(FreeTextRef(1)))
            ),
            "not-allowed"
        );
        assert_eq!(
            refused(&mut authority, note(Actor::Facilitator, Value::Unit)),
            "bad-answer"
        );
        assert_eq!(
            refused(
                &mut authority,
                note(Actor::Facilitator, Value::Name(name!("hi")))
            ),
            "bad-answer"
        );
    }

    #[test]
    fn notes_take_no_settings() {
        assert!(Notes.check_settings(&TALK, &Value::Unit).is_ok());
        assert!(Notes.check_settings(&TALK, &Value::Bool(true)).is_err());
    }
}
