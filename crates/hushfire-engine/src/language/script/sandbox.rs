//! Where scripts run: Rhai with only what a calculation needs, and a limit on everything.

use std::collections::{BTreeMap, BTreeSet};

use rhai::packages::{
    ArithmeticPackage, BasicArrayPackage, BasicIteratorPackage, BasicMapPackage, BasicMathPackage,
    BasicStringPackage, LogicPackage, MoreStringPackage, Package,
};
use rhai::{
    AST, ASTNode, Dynamic, Engine, Expr, FnCallExpr, OptimizationLevel, Position, Scope, Stmt,
};

use super::{ScriptError, ScriptProblem, convert, input, problem};
use crate::id::{FreeTextRef, Name, SeatId};
use crate::suggest::closest;
use crate::value::Value;

/// How much one run may do. They count what the script does and not how long it takes, so it stops
/// at the same place on every machine.
const MAX_STEPS: u64 = 20_000;
const MAX_CALLS: usize = 16;
const MAX_VARIABLES: usize = 100;
const MAX_FUNCTIONS: usize = 50;
const MAX_ITEMS: usize = 500;
const MAX_TEXT: usize = 2_000;
const MAX_NESTING: usize = 32;

/// Every function a script can call, besides its own. Anything else is refused before it runs, so
/// what a newer Rhai adds has to be let in here.
pub(in crate::language) const FUNCTIONS: [&str; 52] = [
    // Numbers.
    "abs",
    "is_even",
    "is_odd",
    "is_zero",
    "max",
    "min",
    "range",
    "sign",
    // Lists. Many work on maps too.
    "all",
    "append",
    "chop",
    "clear",
    "contains",
    "dedup",
    "drain",
    "extract",
    "filter",
    "find",
    "find_map",
    "for_each",
    "get",
    "index_of",
    "insert",
    "is_empty",
    "len",
    "map",
    "order",
    "order_by",
    "order_desc",
    "pad",
    "pop",
    "push",
    "reduce",
    "reduce_rev",
    "remove",
    "retain",
    "reverse",
    "set",
    "shift",
    "some",
    "sort",
    "sort_by",
    "sort_desc",
    "splice",
    "split",
    "truncate",
    "zip",
    // Maps.
    "keys",
    "values",
    // Names, and what something is.
    "ends_with",
    "starts_with",
    "type_of",
];

/// A pack's scripts, read, and what runs them.
#[derive(Debug, Default)]
pub(super) struct Sandbox {
    /// `None` when there are no scripts, so games without them don't build it.
    engine: Option<Engine>,
    scripts: BTreeMap<Name, AST>,
}

impl Sandbox {
    pub(super) fn new(
        sources: &BTreeMap<Name, String>,
        inputs: &BTreeMap<Name, Vec<Name>>,
    ) -> Result<Self, Vec<(Name, ScriptError)>> {
        if sources.is_empty() {
            return Ok(Self::default());
        }
        let engine = engine();
        let mut scripts = BTreeMap::new();
        let mut errors = Vec::new();
        for (name, source) in sources {
            let given = inputs.get(name).map_or(&[][..], Vec::as_slice);
            match read(&engine, source, given) {
                Ok(script) => {
                    scripts.insert(name.clone(), script);
                }
                Err(error) => errors.push((name.clone(), error)),
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        Ok(Self {
            engine: Some(engine),
            scripts,
        })
    }

    pub(super) fn run(
        &self,
        script: &Name,
        inputs: &BTreeMap<Name, Value>,
    ) -> Result<Value, ScriptError> {
        let (Some(engine), Some(script)) = (&self.engine, self.scripts.get(script)) else {
            // The load-time checks don't let an ability name a script that isn't there.
            let why = ScriptProblem::Other(format!("there's no script {script}"));
            return Err(problem::at(Position::NONE, why));
        };
        let mut scope = Scope::new();
        for (name, value) in inputs {
            scope.push_dynamic(input(name), convert::to_script(value));
        }
        let answer = engine
            .eval_ast_with_scope::<Dynamic>(&mut scope, script)
            .map_err(|error| problem::stopped(*error))?;
        convert::from_script(answer)
            .ok_or_else(|| problem::at(Position::NONE, ScriptProblem::BadAnswer))
    }
}

/// Rhai as scripts get it. It starts with nothing at all, and `LanguageCorePackage` is left out on
/// purpose: it can make the server sleep.
fn engine() -> Engine {
    let mut engine = Engine::new_raw();
    engine.register_global_module(ArithmeticPackage::new().as_shared_module());
    engine.register_global_module(LogicPackage::new().as_shared_module());
    engine.register_global_module(BasicMathPackage::new().as_shared_module());
    engine.register_global_module(BasicStringPackage::new().as_shared_module());
    engine.register_global_module(MoreStringPackage::new().as_shared_module());
    engine.register_global_module(BasicIteratorPackage::new().as_shared_module());
    engine.register_global_module(BasicArrayPackage::new().as_shared_module());
    engine.register_global_module(BasicMapPackage::new().as_shared_module());
    engine
        .register_type_with_name::<SeatId>("seat")
        .register_fn("==", |a: SeatId, b: SeatId| a == b)
        .register_fn("!=", |a: SeatId, b: SeatId| a != b)
        .register_type_with_name::<FreeTextRef>("text")
        .register_fn("==", |a: FreeTextRef, b: FreeTextRef| a == b)
        .register_fn("!=", |a: FreeTextRef, b: FreeTextRef| a != b);
    engine
        .set_max_operations(MAX_STEPS)
        .set_max_call_levels(MAX_CALLS)
        .set_max_variables(MAX_VARIABLES)
        .set_max_functions(MAX_FUNCTIONS)
        .set_max_array_size(MAX_ITEMS)
        .set_max_map_size(MAX_ITEMS)
        .set_max_string_size(MAX_TEXT)
        .set_max_expr_depths(MAX_NESTING, MAX_NESTING)
        .set_strict_variables(true)
        // What a script does is what's written, whatever a later Rhai can make faster.
        .set_optimization_level(OptimizationLevel::None);
    engine.disable_symbol("eval");
    engine.on_print(|_| {});
    engine.on_debug(|_, _, _| {});
    engine
}

/// Reads a script, and checks that everything it names is there.
fn read(engine: &Engine, source: &str, inputs: &[Name]) -> Result<AST, ScriptError> {
    let inputs: Vec<String> = inputs.iter().map(input).collect();
    let mut scope = Scope::new();
    for name in &inputs {
        scope.push(name.clone(), ());
    }
    let script = engine
        .compile_with_scope(&scope, source)
        .map_err(|error| problem::unreadable(&error, source, &inputs))?;
    let own: BTreeSet<String> = script.iter_functions().map(|f| f.name.to_owned()).collect();
    let mut unknown = None;
    let mut check = |call: &FnCallExpr, position: Position| {
        let name = call.name.as_str();
        // Operators are calls too.
        let is_word = name.starts_with(|c: char| c.is_alphabetic() || c == '_');
        if is_word && !own.contains(name) && !FUNCTIONS.contains(&name) {
            unknown = Some((name.to_owned(), position));
        }
        unknown.is_none()
    };
    script.walk(&mut |path: &[ASTNode<'_>]| match path.last() {
        Some(
            ASTNode::Expr(Expr::FnCall(call, at) | Expr::MethodCall(call, at))
            | ASTNode::Stmt(Stmt::FnCall(call, at)),
        ) => check(call, *at),
        _ => true,
    });
    match unknown {
        None => Ok(script),
        Some((name, position)) => {
            let known = own.iter().map(String::as_str).chain(FUNCTIONS);
            let suggestion = closest(&name, known);
            Err(problem::at(
                position,
                ScriptProblem::UnknownFunction { name, suggestion },
            ))
        }
    }
}
