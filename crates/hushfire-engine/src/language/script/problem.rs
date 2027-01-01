//! What Rhai says is wrong, as something a pack's author can act on.

use rhai::{EvalAltResult, ParseError, ParseErrorType, Position};

use super::{ScriptError, ScriptProblem};
use crate::suggest::closest;

pub(super) fn at(position: Position, why: ScriptProblem) -> ScriptError {
    let part = |at: Option<usize>| at.and_then(|at| u32::try_from(at).ok()).unwrap_or(0);
    ScriptError {
        line: part(position.line()),
        column: part(position.position()),
        why,
    }
}

/// Why a script can't be read. `names` are the ones it could have meant.
pub(super) fn unreadable(error: &ParseError, source: &str, names: &[String]) -> ScriptError {
    // Rhai asks for the `;` that would end the last line of a block nobody closed.
    let is_open = || source.matches('{').count() > source.matches('}').count();
    let why = match error.err_type() {
        ParseErrorType::MissingToken(token, _) if token == ";" && is_open() => {
            ScriptProblem::Missing("}".to_owned())
        }
        ParseErrorType::MissingToken(token, _) => ScriptProblem::Missing(token.clone()),
        ParseErrorType::VariableUndefined(name) => ScriptProblem::UnknownName {
            suggestion: closest(name, names.iter().map(String::as_str)),
            name: name.clone(),
        },
        ParseErrorType::LiteralTooLarge(..) => ScriptProblem::TooBig,
        other => {
            let said = other.to_string();
            if said.contains("typo of '=='") {
                ScriptProblem::SetsInsteadOfCompares
            } else {
                ScriptProblem::Unreadable(said)
            }
        }
    };
    at(error.position(), why)
}

/// Why a script stopped.
pub(super) fn stopped(error: EvalAltResult) -> ScriptError {
    let position = error.position();
    let why = match error {
        // What went wrong inside is what matters, and it says where.
        EvalAltResult::ErrorInFunctionCall(_, _, inner, _) => return stopped(*inner),
        EvalAltResult::ErrorTooManyOperations(_) => ScriptProblem::TooLong,
        EvalAltResult::ErrorStackOverflow(_) | EvalAltResult::ErrorTooManyVariables(_) => {
            ScriptProblem::TooDeep
        }
        EvalAltResult::ErrorDataTooLarge(..) => ScriptProblem::TooBig,
        EvalAltResult::ErrorArrayBounds(..)
        | EvalAltResult::ErrorIndexNotFound(..)
        | EvalAltResult::ErrorPropertyNotFound(..)
        | EvalAltResult::ErrorStringBounds(..) => ScriptProblem::NoSuchItem,
        // It reads `push (i64, i64)`, and only the start means something to authors.
        EvalAltResult::ErrorFunctionNotFound(called, _) => {
            let name = called.split(" (").next().unwrap_or_default();
            ScriptProblem::WrongKind(name.to_owned())
        }
        EvalAltResult::ErrorMismatchDataType(wanted, ..)
        | EvalAltResult::ErrorIndexingType(wanted, _) => ScriptProblem::WrongKind(wanted),
        EvalAltResult::ErrorRuntime(said, _) => ScriptProblem::GaveUp(said.to_string()),
        other => ScriptProblem::Other(other.to_string()),
    };
    at(position, why)
}
