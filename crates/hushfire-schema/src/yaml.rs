//! The safe YAML subset packs are written in ([ADR 0009](../../../docs/adr/0009-pack-format.md)).
//!
//! A file is parsed into a tree of [`Node`]s, each with its place in the file, and then read into
//! Rust types through serde. The subset is strict:
//!
//! - **No implicit type guessing.** The Rust type decides what a scalar means. A text field
//!   given `NO` gets the text `NO`; a yes-or-no field accepts only `true` or `false`, and a number
//!   field only a plain, unquoted whole number. Quoting a value always makes it text.
//! - **No anchors, aliases or tags,** so a small file can't expand into a huge one and a value
//!   can't change type by tag.
//! - **No duplicate keys** and only text keys, so every map has one meaning.
//! - **One document per file,** nested no deeper than [`MAX_DEPTH`].
//!
//! Where the type is open, as in module settings, plain `true` and `false` are yes-or-no values,
//! plain whole numbers are numbers, plain `null` or `~` is nothing, and everything else is text.
//! JSON is valid YAML, so authors can write JSON instead.

use std::fmt;

use saphyr_parser::{Event, Parser, ScalarStyle, Span};
use serde::de::{
    self, DeserializeOwned, DeserializeSeed, EnumAccess, IntoDeserializer, MapAccess, SeqAccess,
    VariantAccess, Visitor,
};
use thiserror::Error;

/// How deeply maps and lists may nest in one file.
pub const MAX_DEPTH: usize = 32;

/// A place in a source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Location {
    /// The line, counted from 1.
    pub line: usize,
    /// The column, in characters, counted from 1.
    pub column: usize,
}

impl Location {
    fn of(span: Span) -> Self {
        Self {
            line: span.start.line(),
            column: span.start.col().saturating_add(1),
        }
    }
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.column)
    }
}

/// What went wrong reading a YAML file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Error)]
pub enum YamlProblem {
    /// The file isn't valid YAML.
    #[error("this isn't valid YAML: {0}")]
    Syntax(String),
    /// The file has nothing in it.
    #[error("the file is empty")]
    Empty,
    /// The file holds more than one document.
    #[error("a file can hold only one YAML document")]
    MultipleDocuments,
    /// An anchor (`&name`) or alias (`*name`).
    #[error("anchors and aliases (& and *) aren't allowed; write the value out in full")]
    Alias,
    /// A tag such as `!!str`.
    #[error("tags such as `!!str` aren't allowed; the field decides the type")]
    Tag,
    /// A map key that isn't a scalar.
    #[error("map keys must be plain text")]
    ComplexKey,
    /// A key given twice in one map.
    #[error("the key `{0}` appears more than once in this map")]
    DuplicateKey(String),
    /// Maps and lists nest deeper than [`MAX_DEPTH`].
    #[error("maps and lists nest more than {MAX_DEPTH} deep")]
    TooDeep,
    /// The value doesn't fit the field it's in.
    #[error("{0}")]
    Schema(String),
}

/// A problem reading a YAML file, and where it is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Error)]
#[error("{}{problem}", location.map_or_else(String::new, |l| format!("{l}: ")))]
pub struct YamlError {
    /// Where the problem is, when it's known.
    pub location: Option<Location>,
    /// What the problem is.
    pub problem: YamlProblem,
}

impl YamlError {
    fn new(location: Location, problem: YamlProblem) -> Self {
        Self {
            location: Some(location),
            problem,
        }
    }

    /// Adds a location if the error doesn't have one yet. The innermost node adds it first.
    fn at(mut self, location: Location) -> Self {
        self.location.get_or_insert(location);
        self
    }
}

impl de::Error for YamlError {
    fn custom<T: fmt::Display>(msg: T) -> Self {
        Self {
            location: None,
            problem: YamlProblem::Schema(msg.to_string()),
        }
    }
}

/// How a scalar was written, which decides what it can mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Written bare, without quotes.
    Plain,
    /// Quoted or written as a block, so always text.
    Quoted,
}

/// What a node holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeKind {
    /// A single value.
    Scalar {
        /// The value as written, after YAML's own unescaping and folding.
        text: String,
        /// How it was written.
        style: Style,
    },
    /// A list.
    List(Vec<Node>),
    /// A map, in the order written. Keys are scalars and distinct.
    Map(Vec<(Node, Node)>),
}

/// A parsed YAML value and where it starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// What it holds.
    pub kind: NodeKind,
    /// Where it starts.
    pub location: Location,
}

impl Node {
    /// The value under `key`, if this is a map holding it.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Node> {
        match &self.kind {
            NodeKind::Map(entries) => entries
                .iter()
                .find(|(k, _)| k.scalar() == Some(key))
                .map(|(_, v)| v),
            _ => None,
        }
    }

    /// The item at `index`, if this is a list long enough.
    #[must_use]
    pub fn item(&self, index: usize) -> Option<&Node> {
        match &self.kind {
            NodeKind::List(items) => items.get(index),
            _ => None,
        }
    }

    /// The scalar's text, if this is a scalar.
    #[must_use]
    pub fn scalar(&self) -> Option<&str> {
        match &self.kind {
            NodeKind::Scalar { text, .. } => Some(text),
            _ => None,
        }
    }

    /// Reads this node into a Rust type.
    ///
    /// # Errors
    ///
    /// Returns a [`YamlError`] if the node doesn't fit the type.
    pub fn read<T: DeserializeOwned>(&self) -> Result<T, YamlError> {
        T::deserialize(self)
    }
}

/// Parses a file into a tree of nodes.
///
/// # Errors
///
/// Returns a [`YamlError`] if the file isn't valid YAML or leaves the safe subset.
pub fn parse(source: &str) -> Result<Node, YamlError> {
    let mut builder = Builder::default();
    for event in Parser::new_from_str(source) {
        let (event, span) = event.map_err(|e| YamlError {
            location: Some(Location {
                line: e.marker().line(),
                column: e.marker().col().saturating_add(1),
            }),
            problem: YamlProblem::Syntax(e.info().to_owned()),
        })?;
        builder.on(event, span)?;
    }
    builder.root.ok_or(YamlError::new(
        Location { line: 1, column: 1 },
        YamlProblem::Empty,
    ))
}

/// Parses a file and reads it into a Rust type.
///
/// # Errors
///
/// Returns a [`YamlError`] if the file isn't valid YAML, leaves the safe subset or doesn't fit the
/// type.
pub fn from_str<T: DeserializeOwned>(source: &str) -> Result<T, YamlError> {
    parse(source)?.read()
}

enum Open {
    List(Location, Vec<Node>),
    Map(Location, Vec<(Node, Node)>, Option<Node>),
}

#[derive(Default)]
struct Builder {
    stack: Vec<Open>,
    root: Option<Node>,
    documents: usize,
}

impl Builder {
    fn on(&mut self, event: Event<'_>, span: Span) -> Result<(), YamlError> {
        let here = Location::of(span);
        match event {
            Event::DocumentStart(_) => {
                self.documents = self.documents.saturating_add(1);
                if self.documents > 1 {
                    return Err(YamlError::new(here, YamlProblem::MultipleDocuments));
                }
            }
            Event::Alias(_) => return Err(YamlError::new(here, YamlProblem::Alias)),
            Event::Scalar(text, style, anchor, tag) => {
                check_plain(anchor, tag.is_some(), here)?;
                let style = match style {
                    ScalarStyle::Plain => Style::Plain,
                    _ => Style::Quoted,
                };
                let node = Node {
                    kind: NodeKind::Scalar {
                        text: text.into_owned(),
                        style,
                    },
                    location: here,
                };
                self.push(node)?;
            }
            Event::SequenceStart(anchor, tag) => {
                check_plain(anchor, tag.is_some(), here)?;
                self.open(Open::List(here, Vec::new()), here)?;
            }
            Event::MappingStart(anchor, tag) => {
                check_plain(anchor, tag.is_some(), here)?;
                self.open(Open::Map(here, Vec::new(), None), here)?;
            }
            Event::SequenceEnd | Event::MappingEnd => {
                let node = match self.stack.pop() {
                    Some(Open::List(location, items)) => Node {
                        kind: NodeKind::List(items),
                        location,
                    },
                    Some(Open::Map(location, entries, _)) => Node {
                        kind: NodeKind::Map(entries),
                        location,
                    },
                    None => return Ok(()),
                };
                self.push(node)?;
            }
            Event::Nothing | Event::StreamStart | Event::StreamEnd | Event::DocumentEnd => {}
        }
        Ok(())
    }

    fn open(&mut self, container: Open, here: Location) -> Result<(), YamlError> {
        if self.stack.len() >= MAX_DEPTH {
            return Err(YamlError::new(here, YamlProblem::TooDeep));
        }
        self.stack.push(container);
        Ok(())
    }

    fn push(&mut self, node: Node) -> Result<(), YamlError> {
        match self.stack.last_mut() {
            None => self.root = Some(node),
            Some(Open::List(_, items)) => items.push(node),
            Some(Open::Map(_, entries, pending)) => {
                if let Some(key) = pending.take() {
                    entries.push((key, node));
                } else {
                    let Some(text) = node.scalar() else {
                        return Err(YamlError::new(node.location, YamlProblem::ComplexKey));
                    };
                    if entries.iter().any(|(k, _)| k.scalar() == Some(text)) {
                        return Err(YamlError::new(
                            node.location,
                            YamlProblem::DuplicateKey(text.to_owned()),
                        ));
                    }
                    *pending = Some(node);
                }
            }
        }
        Ok(())
    }
}

fn check_plain(anchor: usize, tagged: bool, here: Location) -> Result<(), YamlError> {
    if anchor != 0 {
        return Err(YamlError::new(here, YamlProblem::Alias));
    }
    if tagged {
        return Err(YamlError::new(here, YamlProblem::Tag));
    }
    Ok(())
}

// Reading nodes into Rust types.

impl Node {
    fn plain(&self) -> Option<&str> {
        match &self.kind {
            NodeKind::Scalar {
                text,
                style: Style::Plain,
            } => Some(text),
            _ => None,
        }
    }

    fn is_null(&self) -> bool {
        matches!(self.plain(), Some("null" | "~" | ""))
    }

    fn describe(&self) -> &'static str {
        match &self.kind {
            NodeKind::Scalar {
                style: Style::Quoted,
                ..
            } => "quoted text",
            NodeKind::Scalar { .. } => "a plain value",
            NodeKind::List(_) => "a list",
            NodeKind::Map(_) => "a map",
        }
    }

    fn expected(&self, what: &str) -> YamlError {
        YamlError::new(
            self.location,
            YamlProblem::Schema(format!("expected {what}, found {}", self.describe())),
        )
    }

    fn integer<T: TryFrom<i128>>(&self, what: &str) -> Result<T, YamlError> {
        let text = self
            .plain()
            .ok_or_else(|| self.expected("a whole number"))?;
        parse_integer(text)
            .and_then(|n| T::try_from(n).ok())
            .ok_or_else(|| {
                YamlError::new(
                    self.location,
                    YamlProblem::Schema(format!("expected {what}, found `{text}`")),
                )
            })
    }
}

/// A plain whole number: an optional minus sign and decimal digits, with no leading zeros.
fn parse_integer(text: &str) -> Option<i128> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let well_formed = !digits.is_empty()
        && digits.len() <= 20
        && digits.bytes().all(|b| b.is_ascii_digit())
        && (digits == "0" || !digits.starts_with('0'));
    if well_formed { text.parse().ok() } else { None }
}

macro_rules! integers {
    ($($method:ident => $visit:ident: $ty:ty, $what:literal;)*) => {
        $(
            fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, YamlError> {
                let n: $ty = self.integer($what)?;
                visitor.$visit(n).map_err(|e: YamlError| e.at(self.location))
            }
        )*
    };
}

impl<'de> de::Deserializer<'de> for &'de Node {
    type Error = YamlError;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, YamlError> {
        let result = match &self.kind {
            NodeKind::List(_) => self.deserialize_seq(visitor),
            NodeKind::Map(_) => self.deserialize_map(visitor),
            NodeKind::Scalar { text, style } => match (style, text.as_str()) {
                (Style::Plain, "true") => visitor.visit_bool(true),
                (Style::Plain, "false") => visitor.visit_bool(false),
                (Style::Plain, _) if self.is_null() => visitor.visit_unit(),
                (Style::Plain, t) => match parse_integer(t).and_then(|n| i64::try_from(n).ok()) {
                    Some(n) => visitor.visit_i64(n),
                    None => visitor.visit_str(t),
                },
                (Style::Quoted, t) => visitor.visit_str(t),
            },
        };
        result.map_err(|e: YamlError| e.at(self.location))
    }

    fn deserialize_bool<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, YamlError> {
        let value = match self.plain() {
            Some("true") => true,
            Some("false") => false,
            _ => return Err(self.expected("`true` or `false`")),
        };
        visitor
            .visit_bool(value)
            .map_err(|e: YamlError| e.at(self.location))
    }

    integers! {
        deserialize_i8 => visit_i8: i8, "a whole number from -128 to 127";
        deserialize_i16 => visit_i16: i16, "a whole number from -32768 to 32767";
        deserialize_i32 => visit_i32: i32, "a whole number that fits in 32 bits";
        deserialize_i64 => visit_i64: i64, "a whole number that fits in 64 bits";
        deserialize_u8 => visit_u8: u8, "a whole number from 0 to 255";
        deserialize_u16 => visit_u16: u16, "a whole number from 0 to 65535";
        deserialize_u32 => visit_u32: u32, "a whole number from 0 that fits in 32 bits";
        deserialize_u64 => visit_u64: u64, "a whole number from 0 that fits in 64 bits";
    }

    fn deserialize_f32<V: Visitor<'de>>(self, _: V) -> Result<V::Value, YamlError> {
        Err(self.expected("a whole number; fractions aren't supported"))
    }

    fn deserialize_f64<V: Visitor<'de>>(self, _: V) -> Result<V::Value, YamlError> {
        Err(self.expected("a whole number; fractions aren't supported"))
    }

    fn deserialize_char<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, YamlError> {
        self.deserialize_str(visitor)
    }

    fn deserialize_str<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, YamlError> {
        match &self.kind {
            NodeKind::Scalar { text, .. } => visitor
                .visit_str(text)
                .map_err(|e: YamlError| e.at(self.location)),
            _ => Err(self.expected("text")),
        }
    }

    fn deserialize_string<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, YamlError> {
        self.deserialize_str(visitor)
    }

    fn deserialize_bytes<V: Visitor<'de>>(self, _: V) -> Result<V::Value, YamlError> {
        Err(self.expected("text"))
    }

    fn deserialize_byte_buf<V: Visitor<'de>>(self, _: V) -> Result<V::Value, YamlError> {
        Err(self.expected("text"))
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, YamlError> {
        if self.is_null() {
            visitor.visit_none()
        } else {
            visitor.visit_some(self)
        }
        .map_err(|e: YamlError| e.at(self.location))
    }

    fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, YamlError> {
        if self.is_null() {
            visitor
                .visit_unit()
                .map_err(|e: YamlError| e.at(self.location))
        } else {
            Err(self.expected("`null`"))
        }
    }

    fn deserialize_unit_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, YamlError> {
        self.deserialize_unit(visitor)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, YamlError> {
        visitor
            .visit_newtype_struct(self)
            .map_err(|e: YamlError| e.at(self.location))
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, YamlError> {
        match &self.kind {
            NodeKind::List(items) => visitor
                .visit_seq(Items(items.iter()))
                .map_err(|e: YamlError| e.at(self.location)),
            _ => Err(self.expected("a list")),
        }
    }

    fn deserialize_tuple<V: Visitor<'de>>(
        self,
        _: usize,
        visitor: V,
    ) -> Result<V::Value, YamlError> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_tuple_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: usize,
        visitor: V,
    ) -> Result<V::Value, YamlError> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, YamlError> {
        match &self.kind {
            NodeKind::Map(entries) => visitor
                .visit_map(Entries {
                    entries: entries.iter(),
                    value: None,
                })
                .map_err(|e: YamlError| e.at(self.location)),
            _ => Err(self.expected("a map")),
        }
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, YamlError> {
        self.deserialize_map(visitor)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, YamlError> {
        let access = match &self.kind {
            NodeKind::Scalar { .. } => Variant {
                tag: self,
                value: None,
            },
            NodeKind::Map(entries) => match entries.as_slice() {
                [(tag, value)] => Variant {
                    tag,
                    value: Some(value),
                },
                _ => return Err(self.expected("a choice: one name, or a map with one key")),
            },
            NodeKind::List(_) => {
                return Err(self.expected("a choice: one name, or a map with one key"));
            }
        };
        visitor
            .visit_enum(access)
            .map_err(|e: YamlError| e.at(self.location))
    }

    fn deserialize_identifier<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, YamlError> {
        self.deserialize_str(visitor)
    }

    fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, YamlError> {
        visitor.visit_unit()
    }
}

struct Items<'de>(std::slice::Iter<'de, Node>);

impl<'de> SeqAccess<'de> for Items<'de> {
    type Error = YamlError;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, YamlError> {
        self.0
            .next()
            .map(|node| {
                seed.deserialize(node)
                    .map_err(|e: YamlError| e.at(node.location))
            })
            .transpose()
    }
}

struct Entries<'de> {
    entries: std::slice::Iter<'de, (Node, Node)>,
    value: Option<&'de Node>,
}

impl<'de> MapAccess<'de> for Entries<'de> {
    type Error = YamlError;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, YamlError> {
        let Some((key, value)) = self.entries.next() else {
            return Ok(None);
        };
        self.value = Some(value);
        // Keys are always text, even when they look like numbers.
        let text = key.scalar().unwrap_or_default();
        seed.deserialize(text.into_deserializer())
            .map(Some)
            .map_err(|e: YamlError| e.at(key.location))
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, YamlError> {
        let value = self
            .value
            .take()
            .ok_or_else(|| de::Error::custom("a map value was read before its key"))?;
        seed.deserialize(value)
            .map_err(|e: YamlError| e.at(value.location))
    }
}

struct Variant<'de> {
    tag: &'de Node,
    value: Option<&'de Node>,
}

impl<'de> EnumAccess<'de> for Variant<'de> {
    type Error = YamlError;
    type Variant = Self;

    fn variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<(T::Value, Self), YamlError> {
        let Some(text) = self.tag.scalar() else {
            return Err(self.tag.expected("a name"));
        };
        let location = self.tag.location;
        let tag = seed
            .deserialize(text.into_deserializer())
            .map_err(|e: YamlError| e.at(location))?;
        Ok((tag, self))
    }
}

impl<'de> VariantAccess<'de> for Variant<'de> {
    type Error = YamlError;

    fn unit_variant(self) -> Result<(), YamlError> {
        match self.value {
            None => Ok(()),
            Some(value) => Err(value.expected("nothing after this choice")),
        }
    }

    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, YamlError> {
        match self.value {
            Some(value) => seed.deserialize(value),
            None => Err(self.tag.expected("a map with a value for this choice")),
        }
    }

    fn tuple_variant<V: Visitor<'de>>(self, _: usize, visitor: V) -> Result<V::Value, YamlError> {
        match self.value {
            Some(value) => de::Deserializer::deserialize_seq(value, visitor),
            None => Err(self.tag.expected("a list for this choice")),
        }
    }

    fn struct_variant<V: Visitor<'de>>(
        self,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, YamlError> {
        match self.value {
            Some(value) => de::Deserializer::deserialize_map(value, visitor),
            None => Err(self.tag.expected("a map for this choice")),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde::Deserialize;

    use super::*;

    #[derive(Debug, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "kebab-case")]
    struct Sample {
        country: String,
        count: u32,
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        tags: Vec<String>,
    }

    #[derive(Debug, PartialEq, Deserialize)]
    #[serde(rename_all = "kebab-case")]
    enum Choice {
        Plain,
        WithValue(u32),
    }

    fn problem(source: &str) -> YamlError {
        from_str::<Sample>(source).unwrap_err()
    }

    #[test]
    fn the_field_decides_what_a_scalar_means() {
        let sample: Sample = from_str("country: NO\ncount: 3\ntags: [yes, 1.0, null]").unwrap();
        assert_eq!(
            sample,
            Sample {
                country: "NO".into(),
                count: 3,
                enabled: false,
                tags: vec!["yes".into(), "1.0".into(), "null".into()],
            }
        );
    }

    #[test]
    fn yes_and_no_aren_t_booleans() {
        let err = problem("country: x\ncount: 1\nenabled: yes");
        assert_eq!(
            err.location,
            Some(Location {
                line: 3,
                column: 10
            })
        );
        assert_eq!(
            err.problem,
            YamlProblem::Schema("expected `true` or `false`, found a plain value".into())
        );
    }

    #[test]
    fn quoted_numbers_are_text() {
        let err = problem("country: x\ncount: '3'");
        assert_eq!(
            err.to_string(),
            "2:8: expected a whole number, found quoted text"
        );
    }

    #[test]
    fn numbers_must_be_plain_whole_numbers_in_range() {
        for bad in ["0x10", "1e3", "007", "1.5", "-1", "+1", "4294967296"] {
            let err = problem(&format!("country: x\ncount: {bad}"));
            assert_eq!(err.location, Some(Location { line: 2, column: 8 }), "{bad}");
        }
    }

    #[test]
    fn unknown_and_missing_fields_point_at_the_problem() {
        let err = problem("country: x\ncount: 1\ncolour: red");
        assert_eq!(err.location, Some(Location { line: 3, column: 1 }));
        assert!(err.to_string().contains("unknown field `colour`"), "{err}");

        let err = problem("country: x");
        assert_eq!(err.to_string(), "1:1: missing field `count`");
    }

    #[test]
    fn anchors_aliases_and_tags_are_refused() {
        let alias = parse("a: &x 1\nb: *x").unwrap_err();
        assert_eq!(alias.problem, YamlProblem::Alias);
        let tag = parse("a: !!int 1").unwrap_err();
        assert_eq!(tag.problem, YamlProblem::Tag);
    }

    #[test]
    fn duplicate_keys_are_refused() {
        let err = parse("a: 1\nb: 2\na: 3").unwrap_err();
        assert_eq!(
            err,
            YamlError::new(
                Location { line: 3, column: 1 },
                YamlProblem::DuplicateKey("a".into())
            )
        );
    }

    #[test]
    fn complex_keys_and_extra_documents_are_refused() {
        assert_eq!(
            parse("? [a]\n: 1").unwrap_err().problem,
            YamlProblem::ComplexKey
        );
        assert_eq!(
            parse("a: 1\n---\nb: 2").unwrap_err().problem,
            YamlProblem::MultipleDocuments
        );
    }

    #[test]
    fn deep_nesting_is_refused() {
        let nested = |depth| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        let deep = nested(MAX_DEPTH + 1);
        assert_eq!(parse(&deep).unwrap_err().problem, YamlProblem::TooDeep);
        assert!(parse(&nested(MAX_DEPTH)).is_ok());
    }

    #[test]
    fn empty_files_and_bad_syntax_are_reported() {
        assert_eq!(parse("").unwrap_err().problem, YamlProblem::Empty);
        let err = parse("a: [1, 2").unwrap_err();
        assert!(matches!(err.problem, YamlProblem::Syntax(_)), "{err}");
        assert!(err.location.is_some());
    }

    #[test]
    fn choices_are_a_name_or_a_map_with_one_key() {
        assert_eq!(from_str::<Choice>("plain").unwrap(), Choice::Plain);
        assert_eq!(
            from_str::<Choice>("with-value: 4").unwrap(),
            Choice::WithValue(4)
        );
        let err = from_str::<Choice>("{plain: 1, with-value: 2}").unwrap_err();
        assert!(err.to_string().contains("map with one key"), "{err}");
    }

    #[test]
    fn json_reads_the_same_as_yaml() {
        let yaml: Sample = from_str("country: x\ncount: 2\ntags: [a]").unwrap();
        let json: Sample = from_str(r#"{"country": "x", "count": 2, "tags": ["a"]}"#).unwrap();
        assert_eq!(yaml, json);
    }

    #[test]
    fn open_values_follow_the_core_rules_without_guessing_further() {
        #[derive(Debug, PartialEq, Deserialize)]
        #[serde(untagged)]
        enum Open {
            Bool(bool),
            Int(i64),
            Text(String),
            Unit(()),
        }
        let values: BTreeMap<String, Open> =
            from_str("a: true\nb: '12'\nc: 12\nd: NO\ne: ~\nf: 1.5").unwrap();
        assert_eq!(values["a"], Open::Bool(true));
        assert_eq!(values["b"], Open::Text("12".into()));
        assert_eq!(values["c"], Open::Int(12));
        assert_eq!(values["d"], Open::Text("NO".into()));
        assert_eq!(values["e"], Open::Unit(()));
        assert_eq!(values["f"], Open::Text("1.5".into()));
    }

    #[test]
    fn keys_that_look_like_numbers_are_text() {
        let values: BTreeMap<String, u32> = from_str("1: 2\ntrue: 3").unwrap();
        assert_eq!(values["1"], 2);
        assert_eq!(values["true"], 3);
    }
}
