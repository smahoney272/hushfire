//! Free text a view mentions ([ADR 0025](../../../../docs/adr/0025-free-text-in-prompts.md)).
//!
//! Free text is kept outside the log, so a view names it by identifier only. The authority looks
//! up the words of exactly the texts a viewer's own view and story mention, and sends them beside
//! the view, so nobody is given words their screen doesn't show.

use std::collections::BTreeSet;

use super::prompt::{Answer, Prompt, PromptKind};
use super::text::{Detail, Text};
use super::view::{FactValue, Line, Narrator, Table, Told, View, You};
use crate::id::FreeTextRef;

/// Every stored text that `view` and `lines` mention.
#[must_use]
pub fn mentioned(view: &View, lines: &[Line]) -> BTreeSet<FreeTextRef> {
    let mut found = Found::default();
    found.table(&view.table);
    if let Some(you) = &view.you {
        found.you(you);
    }
    if let Some(narrator) = &view.narrator {
        found.narrator(narrator);
    }
    for line in lines {
        found.text(&line.text);
    }
    found.0
}

#[derive(Default)]
struct Found(BTreeSet<FreeTextRef>);

impl Found {
    fn id(&mut self, decimal: &str) {
        if let Ok(id) = decimal.parse() {
            self.0.insert(FreeTextRef(id));
        }
    }

    fn detail(&mut self, detail: &Detail) {
        match detail {
            Detail::FreeText(id) => self.id(id),
            Detail::List(items) => {
                for item in items {
                    self.detail(item);
                }
            }
            Detail::Map(entries) => {
                for entry in entries.values() {
                    self.detail(entry);
                }
            }
            Detail::Nothing
            | Detail::YesNo(_)
            | Detail::Number(_)
            | Detail::Name(_)
            | Detail::Seat(_) => {}
        }
    }

    fn text(&mut self, text: &Text) {
        for d in text.details.values() {
            self.detail(d);
        }
    }

    fn fact(&mut self, fact: &FactValue) {
        self.detail(&fact.value);
    }

    fn told(&mut self, told: &Told) {
        self.detail(&told.value);
    }

    fn answer(&mut self, answer: &Answer) {
        if let Answer::Written(id) = answer {
            self.id(id);
        }
    }

    fn prompt(&mut self, prompt: &Prompt) {
        self.text(&prompt.wording);
        if let Some(pass) = &prompt.pass {
            self.text(pass);
        }
        if let Some(current) = &prompt.current {
            self.answer(current);
        }
        if let PromptKind::ChooseOptions { choices, .. } = &prompt.kind {
            for c in choices {
                self.text(&c.wording);
            }
        }
    }

    fn table(&mut self, table: &Table) {
        for seat in &table.seats {
            for t in &seat.badges {
                self.text(t);
            }
            for f in &seat.revealed {
                self.fact(f);
            }
        }
    }

    fn you(&mut self, you: &You) {
        for t in &you.told {
            self.told(t);
        }
        for p in &you.prompts {
            self.prompt(p);
        }
    }

    fn narrator(&mut self, narrator: &Narrator) {
        for seat in &narrator.seats {
            for f in &seat.facts {
                self.fact(f);
            }
            for f in &seat.appears {
                self.fact(f);
            }
            for told in &seat.told {
                self.told(&told.told);
                self.detail(&told.truth);
            }
            self.you(&seat.you);
        }
        for awake in narrator.night.iter().flat_map(|n| &n.awake) {
            if let Some(chose) = &awake.chose {
                self.answer(chose);
            }
        }
        for waiting in &narrator.waiting {
            self.told(&waiting.told);
            if let Some(truth) = &waiting.truth {
                self.detail(truth);
            }
        }
        for t in &narrator.warnings {
            self.text(t);
        }
        for p in &narrator.prompts {
            self.prompt(p);
        }
        for said in narrator.back.iter().flat_map(|back| &back.said) {
            self.text(&said.text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::{Fact, SeatId};
    use crate::layers::Subject;
    use crate::name;
    use crate::screen::view::Status;

    fn free(id: &str) -> Detail {
        Detail::FreeText(id.to_owned())
    }

    fn table() -> Table {
        Table {
            status: Status::Playing,
            phase: None,
            day: None,
            night: None,
            seats: Vec::new(),
            roles: Vec::new(),
            deadlines: Vec::new(),
            paused: None,
            vote: None,
            leading: None,
            ready: None,
            tracks: Vec::new(),
            winner: None,
        }
    }

    #[test]
    fn texts_are_found_wherever_a_detail_or_an_answer_can_hold_them() {
        let mut wording = Text::new("note");
        wording.details.insert(
            name!("said"),
            Detail::List(vec![Detail::Number(1), free("1")]),
        );
        let mut prompt = Prompt::offered(
            "note",
            name!("note"),
            PromptKind::Write { most: 10 },
            wording,
        );
        prompt.current = Some(Answer::Written("2".to_owned()));
        let view = View {
            host: None,
            table: table(),
            you: Some(You {
                seat: SeatId(0),
                told: vec![Told {
                    about: Subject::Seat(SeatId(1)),
                    fact: Fact(name!("hint")),
                    value: free("3"),
                }],
                prompts: vec![prompt],
                by_hand: vec![],
            }),
            narrator: None,
            reveal: None,
        };
        let mut line = Text::new("noted");
        line.details.insert(name!("words"), free("4"));
        let lines = [Line {
            text: line,
            to: Vec::new(),
            step: None,
        }];
        assert_eq!(
            mentioned(&view, &lines),
            BTreeSet::from([1, 2, 3, 4].map(FreeTextRef))
        );
    }

    #[test]
    fn a_view_without_free_text_mentions_none() {
        let view = View {
            host: None,
            table: table(),
            you: None,
            narrator: None,
            reveal: None,
        };
        assert!(mentioned(&view, &[]).is_empty());
    }
}
