//! JSON Schemas of the files authors write, made from the types that read them
//! ([ADR 0009](../../../docs/adr/0009-pack-format.md)), for editors and the builders.
//!
//! A schema says what one file can hold. What the compiler checks between files, such as that a role's team
//! exists, isn't in it.

use schemars::generate::SchemaSettings;
use schemars::transform::RecursiveTransform;
use schemars::{JsonSchema, Schema};
use serde_json::{Value, json};

use crate::source::{ManifestSource, ModifierSource, RoleSource, RulesSource, SetupSource};

/// Each kind of file's name and its schema: `pack`, `role`, `setup`, `rules` and `modifier`.
#[must_use]
pub fn schemas() -> [(&'static str, Schema); 5] {
    [
        ("pack", of::<ManifestSource>("pack.yaml")),
        ("role", of::<RoleSource>("roles/<role>.yaml")),
        ("setup", of::<SetupSource>("setups/<setup>.yaml")),
        ("rules", of::<RulesSource>("rules/<any>.yaml")),
        ("modifier", of::<ModifierSource>("modifiers/<id>.yaml")),
    ]
}

fn of<T: JsonSchema>(title: &str) -> Schema {
    let settings = SchemaSettings::draft2020_12().for_deserialize();
    let settings = settings.with_transform(RecursiveTransform(tidy));
    let mut schema = settings.into_generator().into_root_schema_for::<T>();
    schema.insert("title".to_owned(), Value::from(title));
    schema
}

/// The descriptions are the types' own documentation, whose links lead nowhere from here. And the compiler reads
/// `true` as a word where a word is wanted, but an editor takes one without quotes as yes or no.
fn tidy(schema: &mut Schema) {
    if let Some(Value::String(text)) = schema.get_mut("description") {
        *text = unlinked(text);
    }
    let word = schema.get("const").and_then(Value::as_str);
    if let Some(plain) = word.and_then(|word| word.parse::<bool>().ok()) {
        schema.remove("const");
        schema.remove("type");
        schema.insert("enum".to_owned(), json!([plain.to_string(), plain]));
    }
}

/// Markdown without its links, which leave their words.
fn unlinked(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('[') {
        out.push_str(before);
        let link = after.split_once(']').and_then(|(words, then)| {
            let to = then.strip_prefix('(').and_then(|to| to.split_once(')'));
            match to {
                Some((_, then)) => Some((words, then)),
                None => words.starts_with('`').then_some((words, then)),
            }
        });
        if let Some((words, then)) = link {
            out.push_str(words);
            rest = then;
        } else {
            out.push('[');
            rest = after;
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_description_keeps_a_links_words_and_every_other_bracket() {
        let text = "A [`Name`] ([ADR 0070](../../0070.md)), or [any](x) of `[a, b]`: [open";
        let want = "A `Name` (ADR 0070), or any of `[a, b]`: [open";
        assert_eq!(unlinked(text), want);
    }
}
