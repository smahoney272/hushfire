//! A pack's text: one Fluent file per language, with a complete base language.
//!
//! Each message is kept as Fluent source, without its comments, so clients can format it with
//! any Fluent implementation. Terms keep their leading `-`.

use std::collections::{BTreeMap, btree_map};

use fluent_syntax::ast::{Entry, Resource};
use fluent_syntax::{parser, serializer};

use crate::diagnostic::{Diagnostic, Diagnostics, Problem};
use crate::yaml::Location;

/// Reads a translation file into its messages, each as Fluent source by identifier.
pub(crate) fn read(file: &str, source: &str, out: &mut Diagnostics) -> BTreeMap<String, String> {
    let resource = match parser::parse(source) {
        Ok(resource) => resource,
        Err((resource, errors)) => {
            for error in errors {
                out.push(Diagnostic::error(
                    file,
                    Some(location(source, error.pos.start)),
                    Problem::Fluent(error.kind.to_string()),
                ));
            }
            resource
        }
    };

    let mut messages = BTreeMap::new();
    for entry in resource.body {
        let (id, entry) = match entry {
            Entry::Message(mut message) => {
                message.comment = None;
                (message.id.name.to_owned(), Entry::Message(message))
            }
            Entry::Term(mut term) => {
                term.comment = None;
                (format!("-{}", term.id.name), Entry::Term(term))
            }
            Entry::Comment(_)
            | Entry::GroupComment(_)
            | Entry::ResourceComment(_)
            | Entry::Junk { .. } => continue,
        };
        let text = serializer::serialize(&Resource { body: vec![entry] });
        match messages.entry(id) {
            btree_map::Entry::Occupied(taken) => out.push(Diagnostic::error(
                file,
                None,
                Problem::DuplicateMessage(taken.key().clone()),
            )),
            btree_map::Entry::Vacant(free) => {
                free.insert(text.trim_end().to_owned());
            }
        }
    }
    messages
}

/// The line and column of a byte offset.
fn location(source: &str, offset: usize) -> Location {
    let before = source.get(..offset).unwrap_or(source);
    let line = before.matches('\n').count().saturating_add(1);
    let column = before
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .chars()
        .count()
        .saturating_add(1);
    Location { line, column }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_kept_as_fluent_source_without_comments() {
        let mut out = Diagnostics::default();
        let messages = read(
            "i18n/en.ftl",
            "# The seer.\nrole-seer = Seer\n    .help = Learns one team each night.\n-brand = Village\n",
            &mut out,
        );
        assert!(out.0.is_empty(), "{out}");
        assert_eq!(
            messages["role-seer"],
            "role-seer = Seer\n    .help = Learns one team each night."
        );
        assert_eq!(messages["-brand"], "-brand = Village");
    }

    #[test]
    fn spellings_that_mean_the_same_give_the_same_source() {
        let mut out = Diagnostics::default();
        let a = read("a.ftl", "role-seer =   Seer\n", &mut out);
        let b = read("b.ftl", "\n\nrole-seer = Seer", &mut out);
        assert_eq!(a, b);
    }

    #[test]
    fn syntax_errors_and_duplicates_are_reported_with_their_place() {
        let mut out = Diagnostics::default();
        read("i18n/en.ftl", "ok = fine\nbroken\nok = again\n", &mut out);
        let problems: Vec<_> = out.0.iter().map(ToString::to_string).collect();
        assert_eq!(
            problems,
            [
                "i18n/en.ftl:2:7: error: this isn't valid Fluent: Expected a token starting \
                 with \"=\"",
                "i18n/en.ftl: error: message `ok` is defined more than once",
            ]
        );
    }
}
