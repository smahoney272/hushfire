//! Random choices, from a seeded source, so a failing game can be played again exactly.

use std::num::NonZeroU64;
use std::time::Duration;

use hushfire_engine::id::BatchIndex;
use hushfire_engine::rng::{DetRng, Seed};
use hushfire_engine::screen::check::answers;
use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::{Answer, Prompt, PromptKind, Standing};
use hushfire_games::pack::{CHOICE_PROMPTS, RECORD_PROMPTS};

/// What a simulated person writes when asked to. It says what wrote it, like their names do.
const WORDS: &str = "A note from a simulated player (sim)";

/// Whether a simulated person might answer `prompt` unasked. They never volunteer words, such as
/// a Narrator's note, the Narrator's records of what people said, or a secret choice for the
/// table to make: those are for real people, and every extra step would change a game's course
/// from the same dice.
#[must_use]
pub fn volunteers(prompt: &Prompt) -> bool {
    !matches!(prompt.kind, PromptKind::Write { .. })
        && !RECORD_PROMPTS.contains(&prompt.label)
        && !CHOICE_PROMPTS.contains(&prompt.label)
}

/// Every answer a simulated person might give to `prompt`: any the engine's checks would make,
/// and some words for a prompt that asks for them.
#[must_use]
pub fn possible(prompt: &Prompt) -> Vec<Answer> {
    let mut all = answers(prompt);
    if let PromptKind::Write { most } = prompt.kind {
        let most = usize::try_from(most).unwrap_or(usize::MAX);
        all.push(Answer::Text(WORDS.chars().take(most).collect()));
    }
    all
}

/// One simulated player's source of randomness.
#[derive(Debug)]
pub struct Dice(DetRng);

impl Dice {
    /// The dice for player `who` in the game played with `seed`. Every player's are different.
    #[must_use]
    pub fn new(seed: u64, who: u64) -> Self {
        Self(DetRng::for_batch(&Seed::from_u64(seed), BatchIndex(who)))
    }

    /// A number in `0..bound`, or 0 if `bound` is 0.
    pub fn below(&mut self, bound: u64) -> u64 {
        NonZeroU64::new(bound).map_or(0, |bound| self.0.below(bound))
    }

    /// Whether something with a chance of `per_mille` in a thousand happens.
    pub fn chance(&mut self, per_mille: u16) -> bool {
        self.below(1000) < u64::from(per_mille)
    }

    /// A time between `least` and `most`.
    pub fn between(&mut self, least: Duration, most: Duration) -> Duration {
        let spread = most.saturating_sub(least);
        let millis = u64::try_from(spread.as_millis()).unwrap_or(u64::MAX);
        least + Duration::from_millis(self.below(millis.saturating_add(1)))
    }

    /// One of `items`, or `None` if there are none.
    pub fn choose<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        self.0.choose(items)
    }

    /// Any valid answer to whatever is asked of a screen with `prompts`, or `None` if nothing is.
    ///
    /// A prompt the game is waiting for comes first. Otherwise, with `offered`, any prompt that's
    /// available, such as ending the discussion or dealing again, may be answered. An available
    /// prompt that already has an answer is answered again only if the answer can change.
    pub fn answer(&mut self, prompts: &[Prompt], offered: bool) -> Option<PromptAnswer> {
        let asked: Vec<&Prompt> = prompts
            .iter()
            .filter(|p| p.standing == Standing::Asked && p.current.is_none())
            .collect();
        let pool = if asked.is_empty() && offered {
            prompts
                .iter()
                .filter(|p| p.standing == Standing::Offered && volunteers(p))
                .filter(|p| p.current.is_none() || p.can_change)
                .collect()
        } else {
            asked
        };
        let prompt = *self.choose(&pool)?;
        let answer = self.choose(&possible(prompt))?.clone();
        Some(PromptAnswer {
            prompt: prompt.id.clone(),
            for_seat: None,
            answer,
        })
    }
}

#[cfg(test)]
mod tests {
    use hushfire_engine::name;
    use hushfire_engine::screen::prompt::{Answer, PromptKind};
    use hushfire_engine::screen::text::Text;

    use super::*;

    fn prompt(id: &str, standing: Standing) -> Prompt {
        let kind = PromptKind::YesNo;
        let wording = Text::new(name!("ask"));
        match standing {
            Standing::Asked => Prompt::asked(id, name!("ask"), kind, wording),
            Standing::Offered => Prompt::offered(id, name!("ask"), kind, wording),
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_answers() {
        let prompts = [prompt("a", Standing::Asked), prompt("b", Standing::Asked)];
        let play = |seed| {
            let mut dice = Dice::new(seed, 3);
            (0..20)
                .map(|_| dice.answer(&prompts, false))
                .collect::<Vec<_>>()
        };
        assert_eq!(play(7), play(7));
        assert_ne!(play(7), play(8));
    }

    #[test]
    fn what_the_game_waits_for_comes_first() {
        let prompts = [
            prompt("end", Standing::Offered),
            prompt("vote", Standing::Asked),
        ];
        let mut dice = Dice::new(1, 1);
        for _ in 0..20 {
            let answer = dice.answer(&prompts, true).unwrap();
            assert_eq!(answer.prompt.0, "vote");
        }
    }

    #[test]
    fn the_narrators_tools_are_never_volunteered() {
        for label in RECORD_PROMPTS.into_iter().chain(CHOICE_PROMPTS) {
            let wording = Text::new(label.clone());
            let record = Prompt::offered("r", label, PromptKind::YesNo, wording);
            assert!(!volunteers(&record));
            let mut dice = Dice::new(1, 1);
            assert_eq!(dice.answer(std::slice::from_ref(&record), true), None);
        }
    }

    #[test]
    fn offered_prompts_wait_until_asked_to() {
        let prompts = [prompt("end", Standing::Offered)];
        let mut dice = Dice::new(1, 1);
        assert_eq!(dice.answer(&prompts, false), None);
        assert!(dice.answer(&prompts, true).is_some());
    }

    #[test]
    fn answered_prompts_are_left_alone_unless_they_can_change() {
        let mut answered = prompt("vote", Standing::Asked);
        answered.current = Some(Answer::YesNo(true));
        let mut dice = Dice::new(1, 1);
        assert_eq!(dice.answer(&[answered], true), None);
    }

    #[test]
    fn they_write_only_when_asked_and_a_few_words_that_fit() {
        let wording = Text::new(name!("note"));
        let kind = PromptKind::Write { most: 6 };
        let note = Prompt::offered("note", name!("note"), kind.clone(), wording.clone());
        let mut dice = Dice::new(1, 1);
        assert_eq!(dice.answer(std::slice::from_ref(&note), true), None);
        let asked = Prompt::asked("note", name!("note"), kind, wording);
        let answer = dice.answer(std::slice::from_ref(&asked), true).unwrap();
        assert_eq!(answer.answer, Answer::Text("A note".to_owned()));
        assert!(asked.accepts(&answer.answer));
    }
}
