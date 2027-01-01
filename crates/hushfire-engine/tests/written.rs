//! Free text on screens (ADR 0025): who is asked to write, what becomes of what they write, and
//! whose screen is given the words of a stored text.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::collections::BTreeMap;

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::event::Event;
use hushfire_engine::id::{AuthorityEpoch, FreeTextRef, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Edit, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{EventDecl, Module, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::rng::{DetRng, Seed};
use hushfire_engine::screen::build::AnswerError;
use hushfire_engine::screen::check;
use hushfire_engine::screen::describe::{NarratorParts, story};
use hushfire_engine::screen::feed::Feeds;
use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::{Answer, Args, Offer, Prompt, PromptId, PromptKind, Reply};
use hushfire_engine::screen::text::{Detail, Text};
use hushfire_engine::state::GameState;
use hushfire_engine::toy;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Viewer, Visibility, VisibilityClass};

const SEATS: u16 = 4;
const NOTES: ModuleId = ModuleId(name!("notes"));
const TALK: PhaseId = PhaseId(name!("talk"));

/// A module that asks for words: the Narrator for a note, and, wrongly, every seat too.
#[derive(Debug)]
struct Notes;

impl Notes {
    fn offer(id: &str) -> Offer {
        let mut prompt = Prompt::offered(
            id,
            name!("note"),
            PromptKind::Write { most: 280 },
            Text::new("note"),
        );
        prompt.pass = Some(Text::new("note-nothing"));
        Offer {
            prompt,
            reply: Reply::new(name!("note"), Args::Answer).passing(name!("note"), Value::Unit),
        }
    }
}

impl Module for Notes {
    fn id(&self) -> ModuleId {
        NOTES
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![EventDecl::new(name!("noted"), VisibilityClass::TruthOnly)]
    }

    fn handle(
        &self,
        _ctx: &ModuleContext<'_>,
        command: &Command,
        _rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        match (&command.action, &command.args) {
            // Passing writes nothing, so it changes nothing.
            (action, Value::Unit) if *action == name!("note") => Ok(Vec::new()),
            (action, Value::Text(_)) if *action == name!("note") => Ok(vec![Event::Module {
                module: NOTES,
                name: name!("noted"),
                data: Value::Map(BTreeMap::from([(name!("words"), command.args.clone())])),
                visibility: Visibility::TruthOnly,
            }]),
            _ => Err(Refusal(name!("unknown-action"))),
        }
    }

    fn prompts(&self, _view: &SeatView, _settings: &Value) -> Vec<Offer> {
        vec![Self::offer("seat-note")]
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        Some(story(name, data))
    }

    fn narrator(&self, _state: &GameState, _view: &PublicView, _settings: &Value) -> NarratorParts {
        NarratorParts {
            offers: vec![Self::offer("note")],
            ..NarratorParts::default()
        }
    }
}

fn notes_game() -> Game {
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
    Game::new(plan, vec![Box::new(Notes)], SEATS).unwrap()
}

fn started(game: &Game) -> Authority<'_> {
    let mut authority = Authority::new(game, Seed::from_u64(25), AuthorityEpoch(0), None);
    authority
        .answer(Viewer::Truth, &to("start", Answer::Acknowledge))
        .unwrap();
    authority
}

fn to(prompt: &str, answer: Answer) -> PromptAnswer {
    PromptAnswer {
        prompt: PromptId(prompt.to_owned()),
        for_seat: None,
        answer,
    }
}

fn writes(prompts: &[Prompt]) -> Vec<&str> {
    prompts
        .iter()
        .filter(|p| matches!(p.kind, PromptKind::Write { .. }))
        .map(|p| p.id.0.as_str())
        .collect()
}

#[test]
fn only_the_narrator_is_asked_to_write() {
    let game = notes_game();
    let authority = started(&game);

    let narrator = authority.view(Viewer::Truth).narrator.unwrap();
    assert_eq!(writes(&narrator.prompts), vec!["note"]);
    // No seat is asked, on its own screen or in the Narrator's copy of it.
    for seat in &narrator.seats {
        assert_eq!(writes(&seat.you.prompts), Vec::<&str>::new());
        let own = authority.view(Viewer::Seat(seat.seat)).you.unwrap();
        assert_eq!(writes(&own.prompts), Vec::<&str>::new());
    }
    let public = authority.view(Viewer::Public);
    assert!(public.you.is_none() && public.narrator.is_none());
    assert_eq!(check::problems(&authority), Vec::<String>::new());
}

#[test]
fn a_seat_cant_answer_a_write_prompt_it_was_never_shown() {
    let game = notes_game();
    let mut authority = started(&game);
    let logged = authority.log().clone();
    let reason = |error: AnswerError| error.reason().to_string();

    let ana = Viewer::Seat(SeatId(0));
    let own = to("seat-note", Answer::Text("hello".to_owned()));
    assert_eq!(
        reason(authority.answer(ana, &own).unwrap_err()),
        "prompt-closed"
    );
    let for_ana = PromptAnswer {
        for_seat: Some(SeatId(0)),
        ..to("seat-note", Answer::Text("hello".to_owned()))
    };
    assert_eq!(
        reason(authority.answer(Viewer::Truth, &for_ana).unwrap_err()),
        "prompt-closed"
    );
    assert_eq!(authority.log(), &logged);
}

#[test]
fn written_words_are_refused_until_the_authority_can_keep_them() {
    let game = notes_game();
    let mut authority = started(&game);
    let logged = authority.log().clone();
    let reason = |error: AnswerError| error.reason().to_string();
    let mut refuse = |answer: Answer| {
        reason(
            authority
                .answer(Viewer::Truth, &to("note", answer))
                .unwrap_err(),
        )
    };

    assert_eq!(refuse(Answer::Text(String::new())), "bad-answer");
    assert_eq!(refuse(Answer::Text("x".repeat(281))), "bad-answer");
    assert_eq!(refuse(Answer::Written("1".to_owned())), "bad-answer");
    assert_eq!(refuse(Answer::Text("A note".to_owned())), "text-not-kept");
    assert_eq!(authority.log(), &logged);

    // Passing writes nothing, so it still counts.
    authority
        .answer(Viewer::Truth, &to("note", Answer::Pass))
        .unwrap();
}

#[test]
fn kept_words_reach_the_module_by_reference_and_only_the_narrator_sees_them() {
    let game = notes_game();
    let mut authority = started(&game);
    let note = to("note", Answer::Text("Dee hesitated".to_owned()));
    let kept = FreeTextRef(41);

    // An authority that kept the words names them in the command, never the words themselves.
    let input = game
        .respond_keeping(
            authority.log(),
            authority.state(),
            Viewer::Truth,
            &note,
            Some(kept),
        )
        .unwrap();
    let Input::Command(command) = &input else {
        panic!("{input:?}");
    };
    assert_eq!(command.args, Value::Text(kept));
    assert!(!format!("{input:?}").contains("Dee hesitated"));
    authority.submit(input).unwrap();

    // A screen can't name kept words itself, such as someone else's, only send its own.
    for kept in [None, Some(FreeTextRef(7))] {
        let named = to("note", Answer::Written("41".to_owned()));
        let refused = game.respond_keeping(
            authority.log(),
            authority.state(),
            Viewer::Truth,
            &named,
            kept,
        );
        assert_eq!(refused.unwrap_err().reason().as_str(), "bad-answer");
    }

    // Words aren't given in place of an answer that isn't words.
    let pass = to("note", Answer::Pass);
    let input = game.respond_keeping(
        authority.log(),
        authority.state(),
        Viewer::Truth,
        &pass,
        Some(kept),
    );
    assert_eq!(
        input.unwrap(),
        Input::Command(Command {
            actor: Actor::Facilitator,
            module: NOTES,
            action: name!("note"),
            args: Value::Unit,
        })
    );

    // The note is the Narrator's alone.
    let words = BTreeMap::from([(kept, "Dee hesitated".to_owned())]);
    let mut feeds = Feeds::new();
    for viewer in check::viewers(&authority) {
        let mut update = feeds.join(&authority, viewer, None, 1);
        update.add_texts(|id| words.get(&id).cloned());
        let expected = if viewer == Viewer::Truth {
            BTreeMap::from([("41".to_owned(), "Dee hesitated".to_owned())])
        } else {
            BTreeMap::new()
        };
        assert_eq!(update.texts, expected, "{viewer:?}");
    }
}

#[test]
fn a_viewer_is_given_the_words_of_the_texts_its_own_screen_mentions_and_no_others() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = Authority::new(&game, Seed::from_u64(25), AuthorityEpoch(0), None);
    authority
        .answer(Viewer::Truth, &to("start", Answer::Acknowledge))
        .unwrap();
    // The Narrator tells one seat something in their own words, kept outside the log as text 5.
    let cai = SeatId(1);
    authority
        .submit(Input::Edit {
            by: Actor::Facilitator,
            edit: Edit::Tell {
                seat: cai,
                about: Subject::Seat(SeatId(2)),
                fact: toy::HOLDS_TOKEN,
                value: Value::Text(FreeTextRef(5)),
            },
            reason: Some(FreeTextRef(6)),
        })
        .unwrap();
    let kept = BTreeMap::from([
        (FreeTextRef(5), "They were by the well at dusk.".to_owned()),
        (FreeTextRef(6), "The well-keeper's hint.".to_owned()),
        (FreeTextRef(7), "Somebody else's words.".to_owned()),
    ]);

    let mut feeds = Feeds::new();
    let mut given = BTreeMap::new();
    for viewer in check::viewers(&authority) {
        let mut update = feeds.join(&authority, viewer, None, 1);
        update.add_texts(|id| kept.get(&id).cloned());
        given.insert(format!("{viewer:?}"), update.texts);
    }

    let told = BTreeMap::from([("5".to_owned(), kept[&FreeTextRef(5)].clone())]);
    assert_eq!(given["Seat(SeatId(1))"], told);
    // The Narrator sees what the seat was told, and why they said they did it.
    let mut both = told;
    both.insert("6".to_owned(), kept[&FreeTextRef(6)].clone());
    assert_eq!(given["Truth"], both);
    for other in [
        "Public",
        "Seat(SeatId(0))",
        "Seat(SeatId(2))",
        "Seat(SeatId(3))",
    ] {
        assert_eq!(given[other], BTreeMap::new(), "{other}");
    }
    let you = authority.view(Viewer::Seat(cai)).you.unwrap();
    assert_eq!(you.told[0].value, Detail::FreeText("5".to_owned()));
}

#[test]
fn a_text_that_is_no_longer_kept_is_left_out() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = Authority::new(&game, Seed::from_u64(25), AuthorityEpoch(0), None);
    authority
        .answer(Viewer::Truth, &to("start", Answer::Acknowledge))
        .unwrap();
    authority
        .submit(Input::Edit {
            by: Actor::Facilitator,
            edit: Edit::Announce {
                about: Subject::Seat(SeatId(0)),
                fact: toy::HOLDS_TOKEN,
                value: Value::Text(FreeTextRef(9)),
            },
            reason: None,
        })
        .unwrap();
    let mut update = Feeds::new().join(&authority, Viewer::Public, None, 1);
    update.add_texts(|_| None);
    assert!(update.texts.is_empty());
    update.add_texts(|_| Some("A clue for everyone.".to_owned()));
    assert_eq!(
        update.texts,
        BTreeMap::from([("9".to_owned(), "A clue for everyone.".to_owned())])
    );
}
