//! Checks on screens for tests, whatever the game. Enabled by the `toy` feature.
//!
//! Tests play a game and call [`problems`] after each input. The rules are the ones under
//! "Testing" in [screen-format.md](../../../../docs/design/screen-format.md).

use std::collections::{BTreeMap, BTreeSet};

use super::message::PromptAnswer;
use super::prompt::{Answer, Prompt, PromptKind};
use super::text::{Detail, Text};
use super::view::{Line, View};
use crate::engine::Authority;
use crate::id::SeatId;
use crate::name;
use crate::value::Value;
use crate::visibility::Viewer;

/// Everyone who has a screen: the public, each seat and the Narrator.
#[must_use]
pub fn viewers(authority: &Authority<'_>) -> Vec<Viewer> {
    let seats = authority.state().every_seat().into_iter().map(Viewer::Seat);
    [Viewer::Public, Viewer::Truth]
        .into_iter()
        .chain(seats)
        .collect()
}

/// One of each answer a prompt offers.
#[must_use]
pub fn answers(prompt: &Prompt) -> Vec<Answer> {
    let mut answers: Vec<Answer> = match &prompt.kind {
        PromptKind::ChooseSeats { choices, least, .. } => picks(choices, *least)
            .into_iter()
            .map(Answer::Seats)
            .collect(),
        PromptKind::ChooseOptions { choices, least, .. } => picks(choices, *least)
            .into_iter()
            .map(|picked| Answer::Options(picked.into_iter().map(|c| c.id).collect()))
            .collect(),
        PromptKind::YesNo => vec![Answer::YesNo(true), Answer::YesNo(false)],
        PromptKind::Acknowledge => vec![Answer::Acknowledge],
        // The engine's own authority keeps no words, so only passing can count here (ADR 0025).
        PromptKind::Write { .. } => Vec::new(),
    };
    if prompt.pass.is_some() {
        answers.push(Answer::Pass);
    }
    answers
}

/// Each choice in turn, with as many of those after it as have to be picked.
fn picks<T: Clone>(choices: &[T], least: u32) -> Vec<Vec<T>> {
    let size = usize::try_from(least).unwrap_or(usize::MAX).max(1);
    if size > choices.len() {
        return Vec::new();
    }
    (0..choices.len())
        .map(|from| {
            let after = choices.iter().cycle().skip(from);
            after.take(size).cloned().collect()
        })
        .collect()
}

/// Every answer anyone could give now: who sends it, and what they send. The Narrator's include
/// the ones for each seat.
#[must_use]
pub fn open_answers(authority: &Authority<'_>) -> Vec<(Viewer, PromptAnswer)> {
    let mut open = Vec::new();
    let mut add = |by: Viewer, for_seat: Option<SeatId>, prompts: &[Prompt]| {
        for prompt in prompts {
            for answer in answers(prompt) {
                let prompt = prompt.id.clone();
                open.push((
                    by,
                    PromptAnswer {
                        prompt,
                        for_seat,
                        answer,
                    },
                ));
            }
        }
    };
    if let Some(narrator) = authority.view(Viewer::Truth).narrator {
        add(Viewer::Truth, None, &narrator.prompts);
        for seat in narrator.seats {
            add(Viewer::Seat(seat.seat), None, &seat.you.prompts);
            add(Viewer::Truth, Some(seat.seat), &seat.you.prompts);
        }
    }
    open
}

/// What's wrong with the screens as the game stands. Empty when every rule holds.
#[must_use]
pub fn problems(authority: &Authority<'_>) -> Vec<String> {
    let mut problems = Vec::new();
    let public = authority.view(Viewer::Public);
    let narrator = authority.view(Viewer::Truth);
    if public.you.is_some() || public.narrator.is_some() {
        problems.push("the public view has a private section".to_owned());
    }
    for viewer in viewers(authority) {
        let view = authority.view(viewer);
        if view.table != public.table {
            problems.push(format!("{viewer:?} has a different table"));
        }
        if view.host != public.host {
            problems.push(format!("{viewer:?} is told something else of the host"));
        }
        let Viewer::Seat(seat) = viewer else {
            continue;
        };
        if view.narrator.is_some() {
            problems.push(format!("{viewer:?} has the Narrator's section"));
        }
        let copy = narrator
            .narrator
            .iter()
            .flat_map(|n| &n.seats)
            .find(|s| s.seat == seat);
        // The Narrator keeps a copy of each section at the table, not of seats that left.
        let at_table = authority.state().has_seat(seat);
        if at_table && copy.map(|s| &s.you) != view.you.as_ref() {
            problems.push(format!(
                "the Narrator's copy of {viewer:?}'s section differs"
            ));
        }
        let prompts = view.you.iter().flat_map(|you| &you.prompts);
        if prompts
            .into_iter()
            .any(|p| matches!(p.kind, PromptKind::Write { .. }))
        {
            problems.push(format!("{viewer:?} is asked to write"));
        }
        if authority.story(viewer).iter().any(|l| !l.to.is_empty()) {
            problems.push(format!("{viewer:?}'s story says who else saw a line"));
        }
    }
    for (by, answer) in open_answers(authority) {
        if let Err(error) = authority.try_answer(by, &answer) {
            problems.push(format!("{by:?} can't answer {answer:?}: {error}"));
        }
    }
    for prompt in public.host.iter().flat_map(|h| &h.prompts) {
        for answer in answers(prompt) {
            let given = PromptAnswer {
                prompt: prompt.id.clone(),
                for_seat: None,
                answer,
            };
            if let Err(error) = authority.try_host(&given) {
                problems.push(format!("the host can't answer {given:?}: {error}"));
            }
        }
    }
    problems
}

/// Every piece of wording in a view and a story.
#[must_use]
pub fn texts(view: &View, story: &[Line]) -> Vec<Text> {
    let mut texts: Vec<Text> = story.iter().map(|l| l.text.clone()).collect();
    let mut prompt = |p: &Prompt| {
        texts.push(p.wording.clone());
        texts.extend(p.hints.iter().cloned());
        texts.extend(p.pass.clone());
        if let PromptKind::ChooseOptions { choices, .. } = &p.kind {
            texts.extend(choices.iter().map(|c| c.wording.clone()));
        }
    };
    view.you
        .iter()
        .flat_map(|y| &y.prompts)
        .for_each(&mut prompt);
    let host = view.host.iter();
    host.flat_map(|h| &h.prompts).for_each(&mut prompt);
    if let Some(narrator) = &view.narrator {
        narrator.prompts.iter().for_each(&mut prompt);
        let seats = narrator.seats.iter();
        seats.flat_map(|s| &s.you.prompts).for_each(&mut prompt);
    }
    texts.extend(view.narrator.iter().flat_map(|n| n.warnings.clone()));
    texts.extend(view.table.seats.iter().flat_map(|s| s.badges.clone()));
    let revealed = view.reveal.iter().flat_map(|reveal| &reveal.seats);
    texts.extend(revealed.flat_map(|seat| seat.did.iter().map(|deed| deed.what.clone())));
    // The app words where each track stands itself, by the track's name.
    texts.extend(view.table.tracks.iter().map(|track| {
        Text::new("track-now")
            .with(name!("track"), &Value::Name(track.name.clone()))
            .with(name!("at"), &Value::Int(track.at.into()))
            .with(
                name!("end"),
                &Value::Int(track.steps.last().copied().unwrap_or(0).into()),
            )
    }));
    texts
}

/// Fluent messages by key, read from sources in order. The first source to word a key wins.
///
/// It reads only as much Fluent as the checks need. The pack compiler checks the syntax.
#[must_use]
pub fn messages(sources: &[&str]) -> BTreeMap<String, String> {
    let mut messages = BTreeMap::new();
    for source in sources {
        let mut own: BTreeMap<String, String> = BTreeMap::new();
        let mut current: Option<String> = None;
        for line in source.lines() {
            if line.starts_with([' ', '}']) {
                if let Some(text) = current.as_ref().and_then(|key| own.get_mut(key)) {
                    text.push('\n');
                    text.push_str(line);
                }
            } else if let Some((key, text)) = line.split_once(" =")
                && !line.starts_with('#')
            {
                own.insert(key.to_owned(), text.to_owned());
                current = Some(key.to_owned());
            } else {
                current = None;
            }
        }
        for (key, text) in own {
            messages.entry(key).or_insert(text);
        }
    }
    messages
}

/// What `messages` can't word in `text`: a key with no message, a detail a message needs and
/// doesn't get, or a name with no message. A name is worded under its detail's name, such as
/// `phase-night` for a `phase`, or else as a role, a category or a team, as screens word it.
#[must_use]
pub fn unworded(text: &Text, messages: &BTreeMap<String, String>) -> BTreeSet<String> {
    let fallback = || text.fallback.as_ref().and_then(|key| messages.get(key));
    let Some(message) = messages.get(&text.key).or_else(fallback) else {
        return BTreeSet::from([format!("no message `{}`", text.key)]);
    };
    let mut gaps = BTreeSet::new();
    for used in message.split('$').skip(1) {
        let end = used
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .unwrap_or(used.len());
        let (name, _) = used.split_at(end);
        match text.details.iter().find(|(key, _)| key.as_str() == name) {
            None | Some((_, Detail::Nothing)) => {
                gaps.insert(format!("`{}` needs `{name}`", text.key));
            }
            Some((_, detail)) => gaps.extend(
                names(name, detail)
                    .into_iter()
                    .filter(|(kind, value)| {
                        ![kind.as_str(), "role", "category", "team"]
                            .iter()
                            .any(|kind| messages.contains_key(&format!("{kind}-{value}")))
                    })
                    .map(|(kind, value)| {
                        format!("no message `{kind}-{value}`, which `{}` needs", text.key)
                    }),
            ),
        }
    }
    gaps
}

/// The names in a detail, each with the name of the detail it's under: a list's items under the
/// list's, and a map's under their own keys.
fn names(kind: &str, detail: &Detail) -> Vec<(String, String)> {
    match detail {
        Detail::Name(name) => vec![(kind.to_owned(), name.to_string())],
        Detail::List(items) => items.iter().flat_map(|d| names(kind, d)).collect(),
        Detail::Map(entries) => entries
            .iter()
            .flat_map(|(key, d)| names(key.as_str(), d))
            .collect(),
        _ => Vec::new(),
    }
}
