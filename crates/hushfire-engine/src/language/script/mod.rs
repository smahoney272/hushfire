//! Part `script`: a calculation a pack writes in [Rhai](https://rhai.rs), for what the language
//! can't work out ([ADR 0018](../../../../../docs/adr/0018-pack-scripting-language.md)).
//!
//! A script is given values and answers with one. It can't look anything up or change anything:
//! the ability reads what the script needs, through the same lenses as always, and does something
//! with the answer ([ADR 0105](../../../../../docs/adr/0105-scripts-calculate.md)). So nothing a
//! script does can go round protection, malfunction or who sees what.
//!
//! Running them needs the `scripts` feature. Without it the rules still load, so a phone can show
//! a game with scripts that a server runs.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::id::Name;
use crate::value::Value;

#[cfg(feature = "scripts")]
mod convert;
#[cfg(feature = "scripts")]
mod problem;
#[cfg(feature = "scripts")]
pub(super) mod sandbox;

/// Whether this build can read and run scripts.
pub const AVAILABLE: bool = cfg!(feature = "scripts");

/// The most scripts one resolution can run. Past this they all fail, so a pack can't keep a
/// server busy by calling a slow one over and over.
pub const MAX_RUNS: u32 = 200;

/// Something wrong with a script, and where.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Error)]
#[error("line {line}, column {column}: {why}")]
pub struct ScriptError {
    /// The line, from 1. 0 when it isn't about one place.
    pub line: u32,
    /// The column, from 1.
    pub column: u32,
    /// What's wrong.
    pub why: ScriptProblem,
}

/// What can be wrong with a script.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Error)]
pub enum ScriptProblem {
    /// It isn't written correctly.
    #[error("this can't be read as a script: {0}")]
    Unreadable(String),
    /// Something that has to close, or come next, isn't there.
    #[error("`{0}` is missing here")]
    Missing(String),
    /// `=` where a comparison was meant.
    #[error("this sets a value; to compare two values, write `==`")]
    SetsInsteadOfCompares,
    /// A name nothing gives a value.
    #[error("nothing here is called `{name}`{}", did_you_mean(.suggestion.as_deref()))]
    UnknownName {
        /// The name.
        name: String,
        /// A likely fix.
        suggestion: Option<String>,
    },
    /// A function scripts don't have.
    #[error("there's no function `{name}` that scripts can use{}", did_you_mean(.suggestion.as_deref()))]
    UnknownFunction {
        /// Its name.
        name: String,
        /// A likely fix.
        suggestion: Option<String>,
    },
    /// A function or operator got something it can't work with.
    #[error("`{0}` can't work with what it's given here")]
    WrongKind(String),
    /// It took too many steps.
    #[error("it takes too long; look for a loop that never ends")]
    TooLong,
    /// Its functions call each other too deeply.
    #[error("its functions call each other too many times; look for one that calls itself")]
    TooDeep,
    /// A list, map or piece of text got too big.
    #[error("it makes a list, map or piece of text that's too big")]
    TooBig,
    /// It asked for an item that isn't there.
    #[error("it asks for an item that isn't there")]
    NoSuchItem,
    /// It answered with something the game can't use.
    #[error(
        "its answer has to be a number, true or false, a name, a seat, or lists and maps of them"
    )]
    BadAnswer,
    /// It gave up with `throw`.
    #[error("it stopped itself: {0}")]
    GaveUp(String),
    /// A resolution ran too many scripts.
    #[error("too many scripts ran at once")]
    TooMany,
    /// Anything else.
    #[error("it went wrong: {0}")]
    Other(String),
}

fn did_you_mean(suggestion: Option<&str>) -> String {
    suggestion.map_or_else(String::new, |it| format!("; did you mean `{it}`?"))
}

impl ScriptProblem {
    /// Its name in the log, which holds no text.
    pub(crate) const fn name(&self) -> &'static str {
        match self {
            Self::Unreadable(_) | Self::Missing(_) | Self::SetsInsteadOfCompares => "unreadable",
            Self::UnknownName { .. } => "unknown-name",
            Self::UnknownFunction { .. } => "unknown-function",
            Self::WrongKind(_) => "wrong-kind",
            Self::TooLong => "too-long",
            Self::TooDeep => "too-deep",
            Self::TooBig => "too-big",
            Self::NoSuchItem => "no-such-item",
            Self::BadAnswer => "bad-answer",
            Self::GaveUp(_) => "gave-up",
            Self::TooMany => "too-many",
            Self::Other(_) => "other",
        }
    }
}

/// What a script calls an input: its name with `_` for `-`.
#[must_use]
pub fn input(name: &Name) -> String {
    name.as_str().replace('-', "_")
}

/// A pack's scripts, ready to run.
#[derive(Debug, Clone, Default)]
pub struct Scripts {
    sources: BTreeMap<Name, String>,
    #[cfg(feature = "scripts")]
    sandbox: std::sync::Arc<sandbox::Sandbox>,
}

// Two sets of scripts are the same when their sources are.
impl PartialEq for Scripts {
    fn eq(&self, other: &Self) -> bool {
        self.sources == other.sources
    }
}

impl Eq for Scripts {}

impl Scripts {
    /// Reads scripts, each with the inputs every use of it gives.
    ///
    /// # Errors
    ///
    /// Returns every [`ScriptError`] found, with the script's name.
    #[cfg_attr(
        not(feature = "scripts"),
        expect(
            clippy::unnecessary_wraps,
            reason = "nothing's read without the feature"
        )
    )]
    pub(crate) fn new(
        sources: BTreeMap<Name, String>,
        inputs: &BTreeMap<Name, Vec<Name>>,
    ) -> Result<Self, Vec<(Name, ScriptError)>> {
        #[cfg(not(feature = "scripts"))]
        let _ = inputs;
        Ok(Self {
            #[cfg(feature = "scripts")]
            sandbox: sandbox::Sandbox::new(&sources, inputs)?.into(),
            sources,
        })
    }

    /// Whether this build can run them all.
    #[must_use]
    pub fn can_run(&self) -> bool {
        AVAILABLE || self.sources.is_empty()
    }

    /// Runs one with these inputs.
    #[cfg(feature = "scripts")]
    pub(crate) fn run(
        &self,
        script: &Name,
        inputs: &BTreeMap<Name, Value>,
    ) -> Result<Value, ScriptError> {
        self.sandbox.run(script, inputs)
    }

    #[cfg(not(feature = "scripts"))]
    #[expect(clippy::unused_self, reason = "it runs them with the feature")]
    pub(crate) fn run(&self, _: &Name, _: &BTreeMap<Name, Value>) -> Result<Value, ScriptError> {
        // Hosts check `can_run` before they start a game.
        Err(ScriptError {
            line: 0,
            column: 0,
            why: ScriptProblem::Other("this app can't run scripts".to_owned()),
        })
    }
}
