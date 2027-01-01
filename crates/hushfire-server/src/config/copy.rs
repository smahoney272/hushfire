//! An instance's own words for a few parts of the app
//! ([instances.md section 4](../../../../docs/design/instances.md#4-branding)).
//!
//! They're in a Fluent file for each language, beside the instance file, which names them in
//! `[copy]`. The app reads them too, in `apps/web/src/i18n/copy.ts`. The server checks them
//! by the same rules, and needs what they call the Narrator, so nobody else can take that as a name.
//! The fixtures in `crates/hushfire-server/fixtures/instance/copy` keep the two alike.

use std::collections::BTreeMap;
use std::io;

use fluent_syntax::ast::{Entry, Expression, InlineExpression, Message, Pattern, PatternElement};
use fluent_syntax::parser;

use super::ConfigError;
use super::validate::is_language_tag;

/// What the Narrator is called.
const NARRATOR: &str = "narrator";
/// The attribute with what two or more of them are called.
const PLURAL: &str = "plural";

/// The messages an instance can word itself, and the most characters each can have.
const MESSAGES: [(&str, usize); 6] = [
    ("welcome-label", 60),
    ("welcome-heading", 60),
    ("welcome-text", 300),
    (NARRATOR, 24),
    ("space", 24),
    ("group", 24),
];

/// Those that are only what something is called, so they're plain words and need a [`PLURAL`].
const NAMES: [&str; 3] = [NARRATOR, "space", "group"];

/// What a message can put in: the instance's name, and what the Narrator is called.
const VARIABLES: [&str; 2] = ["instance", NARRATOR];

/// An instance's own words, checked.
pub(super) struct Own {
    /// Everything they call the Narrator.
    pub(super) narrators: Vec<String>,
    /// Each language's file as it was read.
    pub(super) sources: BTreeMap<String, String>,
}

/// Checks each language's file. `read` reads a file beside the instance file.
pub(super) fn read(
    files: &BTreeMap<String, String>,
    read: impl Fn(&str) -> io::Result<String>,
) -> Result<Own, ConfigError> {
    let mut narrators = Vec::new();
    let mut sources = BTreeMap::new();
    for (language, file) in files {
        let invalid = |reason: String| ConfigError::Invalid {
            field: format!("copy.{language}"),
            reason,
        };
        if !is_language_tag(language) {
            return Err(invalid("isn't a language tag, such as en or pt-BR".into()));
        }
        if !is_beside(file) {
            return Err(invalid(
                "must be the name of a .ftl file beside this one, such as copy.en.ftl".into(),
            ));
        }
        let source = read(file).map_err(|error| invalid(format!("can't read {file}: {error}")))?;
        let own = check(&source).map_err(|reason| invalid(format!("{file}: {reason}")))?;
        narrators.extend(own);
        sources.insert(language.clone(), source);
    }
    Ok(Own { narrators, sources })
}

/// Whether it's a Fluent file's plain name, with no folder.
fn is_beside(file: &str) -> bool {
    file.strip_suffix(".ftl").is_some_and(|name| {
        !name.is_empty()
            && !name.starts_with('.')
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    })
}

/// Checks one file, and returns what it calls the Narrator, one and several.
fn check(source: &str) -> Result<Vec<String>, String> {
    let resource = parser::parse(source).map_err(|(_, errors)| {
        errors.first().map_or_else(String::new, |error| {
            let before = source.get(..error.pos.start).unwrap_or(source);
            let line = before.matches('\n').count() + 1;
            format!("line {line}: {}", error.kind)
        })
    })?;
    let mut seen = Vec::new();
    let mut narrators = Vec::new();
    for entry in &resource.body {
        let message = match entry {
            Entry::Message(message) => message,
            Entry::Comment(_) | Entry::GroupComment(_) | Entry::ResourceComment(_) => continue,
            Entry::Term(term) => return Err(format!("-{} can't be changed", term.id.name)),
            Entry::Junk { .. } => return Err("isn't Fluent text".to_owned()),
        };
        let id = message.id.name;
        let Some((_, most)) = MESSAGES.iter().find(|(known, _)| *known == id) else {
            let known = MESSAGES.map(|(id, _)| id).join(", ");
            return Err(format!("{id} can't be changed; instances may set {known}"));
        };
        if seen.contains(&id) {
            return Err(format!("{id} is there twice"));
        }
        seen.push(id);
        let words = words(message.value.as_ref(), id, *most)?;
        if NAMES.contains(&id) {
            let several = plural(message, *most)?;
            if id == NARRATOR {
                narrators = vec![words, several];
            }
        } else if let Some(attribute) = message.attributes.first() {
            return Err(format!("{id}.{} can't be changed", attribute.id.name));
        }
    }
    Ok(narrators)
}

/// What several of something are called, which has to be there: it can't be worked out.
fn plural(message: &Message<&str>, most: usize) -> Result<String, String> {
    let id = message.id.name;
    match message.attributes.as_slice() {
        [only] if only.id.name == PLURAL => {
            words(Some(&only.value), &format!("{id}.{PLURAL}"), most)
        }
        _ => Err(format!("{id} needs a .plural, and nothing else")),
    }
}

/// A message's words on one line, without what it puts in.
fn words(pattern: Option<&Pattern<&str>>, id: &str, most: usize) -> Result<String, String> {
    let empty = || format!("{id} has no words");
    let plain = NAMES.contains(&id.split('.').next().unwrap_or(id));
    let mut text = String::new();
    for element in &pattern.ok_or_else(empty)?.elements {
        match element {
            PatternElement::TextElement { value } => text.push_str(value),
            PatternElement::Placeable {
                expression: Expression::Inline(InlineExpression::VariableReference { id: variable }),
            } if !plain && VARIABLES.contains(&variable.name) => {}
            PatternElement::Placeable { .. } if plain => {
                return Err(format!("{id} must be plain words"));
            }
            PatternElement::Placeable { .. } => {
                return Err(format!(
                    "{id} can put in only {{ $instance }} and {{ $narrator }}"
                ));
            }
        }
    }
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return Err(empty());
    }
    if text.chars().any(char::is_control) {
        return Err(format!("{id} has a character that can't be shown"));
    }
    if text.chars().count() > most {
        return Err(format!("{id} must be {most} characters or fewer"));
    }
    Ok(text)
}
