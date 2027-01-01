//! The ability record and its parts: the schema every builder edits
//! ([ADR 0007](../../../../docs/adr/0007-ability-language.md)).
//!
//! An [`Ability`] is a trigger, an optional guard, a body of [`Step`]s and its options. The parts
//! come in five kinds, 43 in all:
//!
//! - 6 [`Trigger`]s say when an ability runs.
//! - 6 selectors in [`Set`] say who or what it works on, combined with set algebra.
//! - 6 [`Cond`]itions, combined with `and`, `or` and `not`.
//! - 8 value expressions in [`Expr`].
//! - 17 effects in [`Step`].
//!
//! The 12 structural constructs are `seq` (a body is a list of steps), `if`, [`Pick`], `each`,
//! `let`, `after`, [`Limit`], [`Until`], [`Order`], [`Flags`], [`Override`](super::rules::Override)
//! and [`Preset`](super::rules::Preset).
//!
//! Every type here serializes in `kebab-case`, so a pack can write abilities as data and the pack
//! compiler can check them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::{ModuleId, Name, PhaseId};
use crate::value::Value;

/// A whole ability: when it runs, what it checks and what it does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Ability {
    /// The ability's identifier, unique in its pack.
    pub id: Name,
    /// When it runs.
    pub trigger: Trigger,
    /// Checked when the trigger fires. The ability does nothing if it's false.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard: Option<Cond>,
    /// What it does, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub body: Vec<Step>,
    /// What it acts on, declared before it resolves.
    #[serde(default, skip_serializing_if = "Signature::is_default")]
    pub signature: Signature,
    /// Uses, order and per-ability switches.
    #[serde(default, skip_serializing_if = "Options::is_default")]
    pub options: Options,
}

/// The declared shape of an ability: its targets, and how it behaves when borrowed or held
/// twice. One of the five additions to version 1.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Signature {
    /// Targets chosen before the body runs. They're published as `action-declared`, which an
    /// intercept can rewrite, and then bound as variables for the body.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<Pick>,
    /// Whose ability it is when another seat runs it.
    #[serde(default, skip_serializing_if = "is_default")]
    pub borrowed: Borrowed,
    /// What happens when one seat holds it more than once.
    #[serde(default, skip_serializing_if = "is_default")]
    pub on_double: OnDouble,
}

impl Signature {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Whose ability a borrowed copy is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Borrowed {
    /// `me` is the seat that holds the copy.
    #[default]
    AsHolder,
    /// `me` is the seat the copy came from.
    AsSource,
}

/// What happens when one seat holds the same ability more than once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum OnDouble {
    /// It runs once.
    #[default]
    Once,
    /// Each copy runs.
    Each,
}

/// An ability's options.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Options {
    /// How often it can be used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<Limit>,
    /// Where it falls in the order.
    #[serde(default, skip_serializing_if = "is_default")]
    pub order: Order,
    /// Per-ability switches.
    #[serde(default, skip_serializing_if = "is_default")]
    pub flags: Flags,
    /// The ability needs a Narrator for a meaningful result. Pack listings show it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub requires_facilitator: bool,
}

impl Options {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// How often an ability can be used.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Limit {
    /// Uses allowed per period.
    pub uses: u32,
    /// The period the uses refill in.
    #[serde(default)]
    pub per: Period,
    /// Phases that must pass after a use before the next.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub cooldown: u32,
    /// The first phase number it can be used in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<i64>,
    /// The last phase number it can be used in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
}

/// The period a [`Limit`] counts uses in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Period {
    /// The whole game.
    #[default]
    Game,
    /// Each day.
    Day,
    /// Each night.
    Night,
    /// Each phase.
    Phase,
}

/// Where an ability falls in the order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Order {
    /// Its slot on the first night.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<i64>,
    /// Its slot on other nights.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other: Option<i64>,
    /// Its priority tier; lower goes first.
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub tier: i64,
    /// The resolution step it runs in, such as `protect` or `kill`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<Name>,
    /// Its layer, for intercepts and statics; lower goes first.
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub layer: i64,
}

/// Per-ability switches.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Flags {
    /// The holder may use it while dead.
    #[serde(default, skip_serializing_if = "is_false")]
    pub dead_ok: bool,
    /// Its use is public.
    #[serde(default, skip_serializing_if = "is_false")]
    pub public: bool,
    /// What its effects do while the holder malfunctions.
    #[serde(default, skip_serializing_if = "is_default")]
    pub on_malf: OnMalf,
}

/// What a malfunctioning ability's effects do. Information is always routed through the false
/// information step; this covers everything else.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum OnMalf {
    /// Nothing happens, but the holder's view looks normal.
    #[default]
    Skip,
    /// The effects happen anyway.
    Run,
    /// The Narrator decides, with "nothing happens" as the default.
    Fac,
}

/// When an ability runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Trigger {
    /// At a phase boundary or a named step in a phase.
    Phase {
        /// The phase.
        phase: PhaseId,
        /// Which boundary.
        #[serde(default)]
        edge: Edge,
        /// Which occurrences of the phase.
        #[serde(default)]
        n: Occurrence,
    },
    /// After an event commits.
    Event {
        /// The event's name.
        event: Name,
        /// Only events this holds for. The event is `event` inside it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filter: Option<Cond>,
    },
    /// When the holder activates it.
    Act {
        /// The window it can be used in, such as `night` or `day`.
        window: Name,
        /// The holder must act.
        #[serde(default, skip_serializing_if = "is_false")]
        mandatory: bool,
        /// The role the holder claims to act as, for bluffing games.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        claim: Option<Name>,
    },
    /// Each time a condition turns from false to true.
    When {
        /// The condition.
        cond: Cond,
        /// Whether it can fire again.
        #[serde(default)]
        rearm: Rearm,
    },
    /// Before an event commits. The body may [`Step::Cancel`] or [`Step::Rewrite`] it.
    Intercept {
        /// The event's name.
        event: Name,
        /// Only events this holds for.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filter: Option<Cond>,
    },
    /// A contribution to a derived value while the ability is active. It has no body: its value
    /// is a pure expression, so statics can't cause effects.
    Static {
        /// The query it contributes to, such as `defence` or `healthy`.
        query: Name,
        /// Only queries this holds for. The query's arguments are `arg`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filter: Option<Cond>,
        /// What it contributes.
        value: Expr,
    },
}

/// A boundary of a phase.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Edge {
    /// When it starts.
    #[default]
    Start,
    /// When it ends.
    End,
    /// At a named step inside it.
    Step(Name),
}

/// Which occurrences of a phase a trigger fires on, counting from 1.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Occurrence {
    /// Every one.
    #[default]
    Any,
    /// Only the first.
    First,
    /// Every one from the second.
    NotFirst,
    /// Only the nth.
    Nth(i64),
    /// Every kth.
    Every(i64),
    /// The one a value names, such as a stored variable.
    Is(Expr),
}

/// Whether a `when` trigger can fire again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Rearm {
    /// Once per game.
    #[default]
    Once,
    /// Each time it turns true.
    Every,
}

/// Which layer a facet read goes through ([ADR 0010](../../../../docs/adr/0010-three-layers.md)).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Lens {
    /// What a checking ability gets: the default inside abilities.
    #[default]
    Seen,
    /// The real state.
    True,
    /// What the subject is shown about themself.
    Believed,
}

/// A value expression. The eight parts are `attr`, `agg`, `dist`, `var`, `table`, `stmt`,
/// `view` and `op`; the rest are literals, references and plumbing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Expr {
    /// A literal value.
    Lit(Value),
    /// A literal name, short for `lit: {name: ...}`.
    Name(Name),
    /// A literal whole number.
    Int(i64),
    /// The seat running the ability.
    Me,
    /// The seat the ability came from: the granter of a granted copy, else `me`.
    Src,
    /// The event that triggered or is being intercepted.
    Event,
    /// The arguments of the query a static is answering.
    Arg,
    /// The item a filter is testing.
    It,
    /// A bound variable: a pick, `let`, `each` or signature target.
    Get(Name),
    /// A preset parameter, replaced when the preset expands.
    Param(Name),
    /// A field of a map value, or an item of a list value.
    Field {
        /// The map or list.
        of: Box<Expr>,
        /// The field name, or the index as digits.
        field: Name,
    },
    /// A condition as a boolean.
    Test(Box<Cond>),
    /// A set as a list, in canonical order.
    Set(Box<Set>),
    /// A derived value that statics contribute to, such as `defence`.
    Query {
        /// The query.
        query: Name,
        /// Its arguments.
        #[serde(default)]
        args: Vec<Expr>,
    },
    /// Part `attr`: read a facet of a seat or role.
    Attr {
        /// The seat, role or token.
        of: Box<Expr>,
        /// The facet, such as `role`, `team`, `alive`, `abilities` or `holder`.
        facet: Name,
        /// Which layer to read.
        #[serde(default, skip_serializing_if = "is_default")]
        lens: Lens,
    },
    /// Part `agg`: aggregate over a finite set.
    Agg {
        /// How to aggregate.
        agg: AggKind,
        /// The set.
        set: Box<Set>,
        /// The value of each item, bound as `it`. Defaults to the item.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        per: Option<Box<Expr>>,
    },
    /// Part `dist`: seats between two seats around the table.
    Dist {
        /// From.
        from: Box<Expr>,
        /// To.
        to: Box<Expr>,
        /// Which way.
        #[serde(default)]
        dir: Dir,
        /// Seats to skip while counting, tested as `it`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        skip: Option<Box<Cond>>,
    },
    /// Part `var`: read a stored variable or counter.
    Var {
        /// The variable.
        name: Name,
        /// Its scope.
        #[serde(default)]
        scope: Scope,
    },
    /// Part `table`: look up a declared table.
    Table {
        /// The table.
        table: Name,
        /// The keys.
        keys: Vec<Expr>,
    },
    /// Part `script`: work a value out with one of the pack's scripts.
    Script {
        /// The script: the name of its file in `scripts/`.
        script: Name,
        /// What it's given, by the name it uses, with `_` for `-`. It can't see anything else.
        #[serde(default)]
        with: BTreeMap<Name, Expr>,
        /// The value if it fails. Nothing if this isn't given.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        otherwise: Option<Box<Expr>>,
    },
    /// Part `stmt`: a typed statement for `tell`.
    Stmt {
        /// The template.
        template: Template,
        /// Its slots.
        slots: BTreeMap<Name, Expr>,
    },
    /// Part `view`: a snapshot of a standard view.
    View {
        /// The view.
        view: ViewKind,
        /// Which layer.
        #[serde(default, skip_serializing_if = "is_default")]
        lens: Lens,
    },
    /// Part `op`: arithmetic and structural operations.
    Op(Box<Op>),
}

/// How [`Expr::Agg`] aggregates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum AggKind {
    /// How many items.
    Count,
    /// The sum of whole numbers.
    Sum,
    /// The smallest.
    Min,
    /// The largest.
    Max,
    /// Each one, as a list in the set's order, such as every player's team for a script.
    List,
}

/// A direction around the table.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Dir {
    /// Clockwise: rising seat numbers.
    Cw,
    /// Counter-clockwise.
    Ccw,
    /// Whichever is shorter, or both for a ring.
    #[default]
    Both,
}

/// Where a variable lives.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Scope {
    /// This ability on this seat. Moves with the role.
    #[default]
    Ability,
    /// The seat's role. Moves with the role.
    Role,
    /// The seat. Stays with the player.
    Player,
    /// A team.
    Team(Box<Expr>),
    /// The game. Phase counters given by the host are read here too.
    Game,
}

/// A statement template for `tell`, each with a falsifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Template {
    /// `who` is `what`.
    Is,
    /// `who` is one of the `options`.
    OneOf,
    /// One of the `seats` is `what`.
    OneIs,
    /// Nobody is `what`.
    None,
    /// `count` seats are `what`.
    Count,
}

/// A standard view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum ViewKind {
    /// Every seat's role, team and life.
    Roster,
    /// This phase's visits.
    Activity,
    /// Every death so far.
    Deaths,
}

/// Part `op`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Op {
    /// a + b.
    Add(Expr, Expr),
    /// a - b.
    Sub(Expr, Expr),
    /// a × b.
    Mul(Expr, Expr),
    /// The smallest.
    Min(Vec<Expr>),
    /// The largest.
    Max(Vec<Expr>),
    /// One of two values.
    If(Cond, Expr, Expr),
    /// The list with every `a` replaced by `b` and every `b` by `a`.
    SwapIn(Expr, Expr, Expr),
}

/// Who or what an ability works on: six selectors and the set algebra over them. Sets are
/// finite, and always iterate in canonical order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Set {
    /// Selector `players`: every seat, living or dead, that passes the filter (tested as `it`).
    Players(#[serde(default)] Option<Cond>),
    /// Selector `ring`: the nearest seats around one.
    Ring {
        /// The seat to count from.
        from: Expr,
        /// Which way.
        #[serde(default)]
        dir: Dir,
        /// How many each way.
        k: Expr,
        /// Seats to pass over, tested as `it`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        skip: Option<Cond>,
    },
    /// Selector `roles`: role definitions.
    Roles {
        /// Which roles.
        #[serde(default)]
        among: RoleScope,
        /// Only roles that pass this, tested as `it`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filter: Option<Cond>,
    },
    /// Selector `log`: earlier events, as maps of their fields.
    Log {
        /// The event's name.
        event: Name,
        /// How far back.
        #[serde(default)]
        window: Window,
        /// Only events that pass this, tested as `it`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filter: Option<Cond>,
    },
    /// Selector `zone`: cards or tokens in a zone.
    Zone {
        /// The zone.
        zone: Name,
        /// The seat that owns it, for per-seat zones such as hands.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        owner: Option<Expr>,
        /// Only this many from the top.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        top: Option<Expr>,
    },
    /// Selector `marks`: markers, as maps.
    Marks {
        /// Only this kind.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<Name>,
        /// Only on this seat.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        holder: Option<Expr>,
        /// Only placed by this seat.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        owner: Option<Expr>,
    },
    /// The given items.
    Of(Vec<Expr>),
    /// A list value as a set.
    Value(Expr),
    /// A preset parameter, replaced when the preset expands.
    Param(Name),
    /// Items of a set that pass a test, as `it`.
    Where(Box<Set>, Cond),
    /// Items in any of the sets.
    Union(Vec<Set>),
    /// Items in every set.
    Inter(Vec<Set>),
    /// Items in the first set but not the second.
    Minus(Box<Set>, Box<Set>),
    /// The first n items, ordered by a key (bound as `it`), then by value.
    Take {
        /// How many.
        n: Expr,
        /// The set.
        set: Box<Set>,
        /// The ordering key.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<Expr>,
    },
    /// One field of each item.
    Project(Box<Set>, Name),
    /// Every pair of an item from the first and one from the second.
    Product(Box<Set>, Box<Set>),
}

/// Which roles [`Set::Roles`] draws from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum RoleScope {
    /// Every role in the rules.
    #[default]
    All,
    /// Roles some seat holds.
    InPlay,
    /// Roles no seat holds.
    NotInPlay,
}

/// How far back [`Set::Log`] looks.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Window {
    /// The whole game.
    #[default]
    Game,
    /// The current phase.
    Phase,
    /// The last k phases, the current one included.
    Phases(i64),
    /// Events since the batch a value names.
    Since(Expr),
}

/// A condition. The six parts are `is`, `has`, `rel`, `in`, `cmp` and `qnt`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Cond {
    /// Always true.
    True,
    /// A preset parameter, replaced when the preset expands.
    Param(Name),
    /// A boolean value.
    Holds(Expr),
    /// Part `is`: a facet has a value.
    Is {
        /// The seat or role.
        of: Expr,
        /// The facet.
        facet: Name,
        /// The value.
        value: Expr,
        /// Which layer.
        #[serde(default, skip_serializing_if = "is_default")]
        lens: Lens,
    },
    /// Part `has`: a marker is present.
    Has {
        /// The seat, or the game when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<Expr>,
        /// The marker kind.
        kind: Name,
        /// Only markers placed by this seat.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        owner: Option<Expr>,
        /// At least this many stacks.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min: Option<Expr>,
    },
    /// Part `rel`: a named relation holds between two seats.
    Rel {
        /// The first seat.
        a: Expr,
        /// The second seat.
        b: Expr,
        /// `adjacent`, a marker kind that links seats, or a declared relation.
        relation: Name,
    },
    /// Part `in`: membership.
    In(Expr, Box<Set>),
    /// Part `cmp`: compare two values.
    Cmp(Expr, CmpOp, Expr),
    /// Part `qnt`: any or all items of a set pass a test.
    Qnt {
        /// Any or all.
        q: Quantifier,
        /// The variable each item is bound to.
        var: Name,
        /// The set.
        set: Box<Set>,
        /// The test.
        test: Box<Cond>,
    },
    /// All of them.
    And(Vec<Cond>),
    /// Any of them.
    Or(Vec<Cond>),
    /// Not this.
    Not(Box<Cond>),
}

/// A comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum CmpOp {
    /// Equal.
    Eq,
    /// Not equal.
    Ne,
    /// Less than.
    Lt,
    /// At most.
    Le,
    /// More than.
    Gt,
    /// At least.
    Ge,
    /// Every item of the first list is in the second.
    Subset,
}

/// A quantifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Quantifier {
    /// At least one.
    Any,
    /// Every one (true for an empty set).
    All,
}

/// One step of a body: one of the 17 effects or a structural construct.
///
/// Serde's derived code is reached through [`Step::serialize`] and [`Step::deserialize`], which
/// the trait impls below wrap so that `judge` with every default reads and writes as the bare
/// word `judge`, as it did before it took options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "json-schema", schemars(transform = judge_alone))]
#[serde(
    remote = "Self",
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Step {
    /// Effect `kill`: attempt a kill. Intercepts see `kill-attempt`, then defence is checked,
    /// then intercepts see `death`.
    Kill {
        /// The seat.
        target: Expr,
        /// Why, for death records.
        #[serde(default = "default_cause")]
        cause: Name,
        /// The attack's strength, against `defence`.
        #[serde(default = "one")]
        tier: Expr,
        /// Ignore defence.
        #[serde(default, skip_serializing_if = "is_false")]
        bypass: bool,
        /// Kill without the table being told: the truth records the death, and a
        /// [`HIDDEN_DEATH`](super::store::HIDDEN_DEATH) fact on the victim says so, which no
        /// module announces until something reveals it
        /// ([ADR 0040](../../../../docs/adr/0040-shown-alive-and-hidden-deaths.md)).
        #[serde(default, skip_serializing_if = "is_false")]
        hidden: bool,
        /// With `hidden`, what the victim knows.
        #[serde(default, skip_serializing_if = "is_default")]
        victim: Victim,
    },
    /// Effect `reveal-deaths`: tells the table of hidden deaths, of the seats in `of` or of every
    /// seat. The modules then announce them as any death, and raise `death-told`.
    RevealDeaths {
        /// The seats whose hidden deaths are revealed. Every hidden death if left out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        of: Option<Set>,
    },
    /// Effect `become`: change true facets such as role, team or life.
    Become {
        /// The seat.
        target: Expr,
        /// The facets and their new values.
        set: BTreeMap<Name, Expr>,
        /// Tell the seat its new facets.
        #[serde(default, skip_serializing_if = "is_false")]
        inform: bool,
        /// What a new role's setup and first-night abilities do. One of the five additions.
        #[serde(default, skip_serializing_if = "is_default")]
        on_enter: OnEnter,
    },
    /// Effect `swap`: exchange facets between two seats in one step.
    Swap {
        /// One seat.
        a: Expr,
        /// The other.
        b: Expr,
        /// The facets.
        facets: Vec<Name>,
        /// What a role that changes seats does with its setup and first-night abilities. Unlike
        /// `become`, a swap owes no first night unless it says so.
        #[serde(default = "OnEnter::skip", skip_serializing_if = "OnEnter::is_skip")]
        on_enter: OnEnter,
    },
    /// Effect `mark`: add or remove a marker.
    Mark {
        /// The seat, or the game when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<Expr>,
        /// The marker kind.
        kind: Name,
        /// Add or remove.
        #[serde(default, skip_serializing_if = "is_default")]
        op: Toggle,
        /// Its value.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<Expr>,
        /// When it expires.
        #[serde(default, skip_serializing_if = "is_default")]
        until: Until,
    },
    /// Effect `set`: write a variable.
    Set {
        /// The variable.
        name: Name,
        /// Its scope.
        #[serde(default)]
        scope: Scope,
        /// The new value, or the amount to add.
        value: Expr,
        /// Add `value` instead of replacing.
        #[serde(default, skip_serializing_if = "is_false")]
        add: bool,
    },
    /// Effect `grant`: give or take away a copy of an ability.
    Grant {
        /// The seat.
        target: Expr,
        /// The ability, or a list of them.
        ability: Expr,
        /// Give or take away.
        #[serde(default, skip_serializing_if = "is_default")]
        op: Toggle,
        /// When it expires.
        #[serde(default, skip_serializing_if = "is_default")]
        until: Until,
        /// Whose team the copy acts for. One of the five additions.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        context: Option<GrantContext>,
        /// What a copy of a first-night ability does when it's granted after the first night: by
        /// default the copy is owed a first night, and acts at its next night turn.
        #[serde(default, skip_serializing_if = "is_default")]
        on_enter: OnEnter,
    },
    /// Effect `use`: run another ability now, with its targets supplied. A used ability can't
    /// `use` again.
    Use {
        /// The ability.
        ability: Name,
        /// Who runs it.
        actor: Expr,
        /// Its signature targets.
        #[serde(default)]
        targets: BTreeMap<Name, Expr>,
    },
    /// Effect `tell`: deliver information, routed through the source's health.
    Tell {
        /// Who learns it.
        to: Set,
        /// What it's about: a seat, or the game when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        about: Option<Expr>,
        /// The fact's name, used to find its falsifier.
        fact: Name,
        /// The true value.
        value: Expr,
        /// Whether it may be false.
        #[serde(default, skip_serializing_if = "is_default")]
        truth: Truth,
        /// How it's delivered.
        #[serde(default, skip_serializing_if = "is_default")]
        kind: TellKind,
    },
    /// Effect `reveal`: a standing view of facets, kept up to date until it expires.
    Reveal {
        /// Who sees.
        to: Set,
        /// Whose facets.
        of: Set,
        /// Which facets.
        facets: Vec<Name>,
        /// Which layer.
        #[serde(default, skip_serializing_if = "is_default")]
        lens: Lens,
        /// When it expires.
        #[serde(default, skip_serializing_if = "is_default")]
        until: Until,
    },
    /// Effect `present`: change how a seat registers to checks, or to itself.
    Present {
        /// The seat.
        of: Expr,
        /// The facet.
        facet: Name,
        /// What it shows as.
        r#as: Expr,
        /// Who sees it.
        #[serde(default, skip_serializing_if = "is_default")]
        to: PresentTo,
        /// When it expires.
        #[serde(default, skip_serializing_if = "is_default")]
        until: Until,
        /// Higher layers win over lower ones.
        #[serde(default, skip_serializing_if = "is_zero_i64")]
        layer: i64,
    },
    /// Effect `channel`: open, close or change a declared channel.
    Channel {
        /// The channel.
        channel: Name,
        /// Open or close.
        #[serde(default, skip_serializing_if = "is_default")]
        op: Toggle,
        /// Extra members, on top of the declared ones.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        members: Option<Set>,
        /// Members whose seat is hidden from the others.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        anonymous: Option<Set>,
        /// When it closes.
        #[serde(default, skip_serializing_if = "is_default")]
        until: Until,
    },
    /// Effect `move`: move cards or tokens between zones.
    Move {
        /// The items.
        items: Set,
        /// From.
        from: ZoneRef,
        /// To.
        to: ZoneRef,
        /// Put them on top rather than at the bottom.
        #[serde(default, skip_serializing_if = "is_false")]
        top: bool,
        /// Shuffle the destination afterwards.
        #[serde(default, skip_serializing_if = "is_false")]
        shuffle: bool,
        /// Who sees the move.
        #[serde(default, skip_serializing_if = "is_default")]
        face: Face,
    },
    /// Effect `emit`: raise a declared pack event.
    Emit {
        /// The event.
        event: Name,
        /// Its fields.
        #[serde(default)]
        fields: BTreeMap<Name, Expr>,
        /// Who sees it, for events declared as seen by seats.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<Set>,
    },
    /// Effect `call`: invoke a standard library module's operation.
    Call {
        /// The module.
        module: ModuleId,
        /// The operation.
        op: Name,
        /// Its arguments.
        #[serde(default)]
        args: BTreeMap<Name, Expr>,
    },
    /// Effect `win`: declare a result.
    Win {
        /// Who.
        who: Set,
        /// What result.
        #[serde(default, skip_serializing_if = "is_default")]
        result: Outcome,
    },
    /// Effect `cancel`: in an intercept only, stop the pending event.
    Cancel,
    /// Effect `rewrite`: in an intercept only, change a field of the pending event.
    Rewrite {
        /// The field.
        field: Name,
        /// Its new value.
        value: Expr,
    },
    /// Construct `if`.
    If {
        /// The condition.
        cond: Cond,
        /// Steps if it holds.
        #[serde(default)]
        then: Vec<Step>,
        /// Steps if it doesn't.
        #[serde(default, rename = "else", skip_serializing_if = "Vec::is_empty")]
        otherwise: Vec<Step>,
    },
    /// Construct `pick`: a choice point.
    Pick(Pick),
    /// Construct `judge`: the Narrator carries out what the ability's words say, which are its
    /// pack text, and says when it's done. Only in `act` and `phase` abilities, which a seat's turn
    /// or action runs, where the Narrator can be asked; the ability then needs a Narrator. With
    /// nobody to ask, it passes. Added to version 1 by the amendment to ADR 0007.
    ///
    /// Written `judge` alone, or `judge: { note: required }`.
    Judge {
        /// Whether the Narrator writes a note of what they did as they say it's done.
        #[serde(default)]
        note: Note,
    },
    /// Construct `each`: run steps for each item of a set, snapshotted first.
    Each {
        /// The variable each item is bound to.
        var: Name,
        /// The set.
        set: Set,
        /// The steps.
        body: Vec<Step>,
    },
    /// Construct `let`: bind a value.
    Let {
        /// The variable.
        var: Name,
        /// The value.
        value: Expr,
    },
    /// Construct `after`: run the rest later, keeping bound variables.
    After {
        /// When.
        when: Later,
        /// The steps.
        body: Vec<Step>,
    },
    /// A preset parameter that stands for steps, replaced when the preset expands.
    Param(Name),
    /// Construct `preset` used as steps: expanded when the rules compile.
    Preset {
        /// The preset.
        preset: Name,
        /// Its arguments.
        #[serde(default)]
        args: BTreeMap<Name, Arg>,
    },
}

fn default_cause() -> Name {
    crate::name!("ability")
}

fn one() -> Expr {
    Expr::Int(1)
}

/// Add or remove.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Toggle {
    /// Add, give or open.
    #[default]
    Add,
    /// Remove, take away or close.
    Remove,
}

/// What the victim of a hidden kill knows
/// ([ADR 0040](../../../../docs/adr/0040-shown-alive-and-hidden-deaths.md)).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Victim {
    /// It isn't told. It plays on as if alive, and its abilities malfunction.
    #[default]
    NotTold,
    /// It's told privately that it's dead, and its abilities do nothing unless they work while
    /// dead.
    Told,
}

impl Victim {
    /// The value the [`HIDDEN_DEATH`](super::store::HIDDEN_DEATH) record keeps.
    #[must_use]
    pub const fn name(self) -> Name {
        match self {
            Self::NotTold => crate::name!("not-told"),
            Self::Told => crate::name!("told"),
        }
    }
}

/// What a role that enters play mid-game, or a granted copy of an ability, does with its setup and
/// first-night abilities.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum OnEnter {
    /// The seat is owed a first night as the role: the host that runs nights gives it a turn in
    /// the role's first-night steps, at the next one to come. Its setup abilities don't run.
    #[default]
    Night,
    /// They don't run.
    Skip,
    /// They run now.
    Apply,
    /// The Narrator decides, with skip as the default.
    Fac,
}

impl OnEnter {
    /// `skip`, the default for a swap.
    #[must_use]
    pub fn skip() -> Self {
        Self::Skip
    }

    /// Whether this is `skip`.
    #[must_use]
    pub fn is_skip(&self) -> bool {
        *self == Self::Skip
    }
}

/// The context a granted copy acts in. One of the five additions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct GrantContext {
    /// The team the copy acts for, read as `me`'s team inside it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<Expr>,
    /// Whose copy it is.
    #[serde(default, skip_serializing_if = "is_default")]
    pub borrowed: Borrowed,
}

/// What a `tell` may say: its decision type
/// ([ADR 0072](../../../../docs/adr/0072-information-policies.md)). Who decides is the Narrator,
/// or the game's [`Policy`](super::information::Policy) without one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Truth {
    /// True, and must be false while the source malfunctions.
    #[default]
    Auto,
    /// Always true.
    True,
    /// Always false.
    False,
    /// True, and may be true or false while the source malfunctions.
    MayBeFalse,
    /// Any answer, true or not, malfunctioning or not.
    Arbitrary,
    /// Any answer, true or not, that the seeded random source picks. Nobody decides.
    Random,
}

/// How a `tell` is delivered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum TellKind {
    /// To each recipient privately.
    #[default]
    Private,
    /// Announced to everyone.
    Public,
}

/// Who a presentation is for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum PresentTo {
    /// Every check by an ability.
    #[default]
    Checks,
    /// Checks by abilities held by these seats.
    Seats(Box<Set>),
    /// The subject's own view of itself: the believed lens.
    Itself,
}

/// A zone, shared or owned by a seat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ZoneRef {
    /// The zone.
    pub zone: Name,
    /// The seat that owns it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<Expr>,
}

/// Who sees a card move.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Face {
    /// Only truth viewers, and the owners of the zones involved.
    #[default]
    Down,
    /// Everyone.
    Up,
    /// Only truth viewers, for cards whose owners don't look at them.
    Unseen,
}

/// A result declared by `win`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Outcome {
    /// They win.
    #[default]
    Win,
    /// They lose.
    Lose,
    /// They win alongside whoever else wins.
    CoWin,
    /// Nobody wins.
    Draw,
}

/// When a marker, copy, presentation, channel or view expires.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Until {
    /// At the end of the game.
    #[default]
    Game,
    /// When the night ends.
    Dawn,
    /// When the day ends.
    Dusk,
    /// When the current phase ends.
    PhaseEnd,
    /// When this phase next starts.
    Next(PhaseId),
    /// When the seat whose ability made it dies.
    SourceDead,
    /// When the seat it's on dies.
    HolderDead,
    /// When the seat whose ability made it no longer holds that ability.
    SourceLosesAbility,
    /// When a condition becomes true, checked after each resolution.
    Cond(Cond),
}

/// When an `after` body runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Later {
    /// At a later step of the current phase.
    Step(Name),
    /// When a phase next starts, optionally at one of its steps.
    Next {
        /// The phase.
        phase: PhaseId,
        /// The step in it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step: Option<Name>,
    },
}

/// Construct `pick`: the only way choices enter the engine. Each decision is an input, so replay
/// stays deterministic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Pick {
    /// The variable the choice is bound to: one item, or a list when `n` is more than 1.
    pub var: Name,
    /// The finite set to choose from.
    pub from: Set,
    /// Who chooses.
    #[serde(default)]
    pub by: Chooser,
    /// How many distinct items.
    #[serde(default = "one_u32", skip_serializing_if = "is_one")]
    pub n: u32,
    /// A test the whole choice must pass, with the choice bound to `var`.
    #[serde(default, rename = "where", skip_serializing_if = "Option::is_none")]
    pub constraint: Option<Cond>,
    /// The chooser may choose nothing.
    #[serde(default, skip_serializing_if = "is_false")]
    pub optional: bool,
    /// Used when nobody answers, or the table always uses defaults.
    #[serde(default, skip_serializing_if = "is_default")]
    pub default: Default,
    /// The kind of prompt.
    #[serde(default, skip_serializing_if = "is_default")]
    pub kind: PromptKind,
    /// The Narrator may choose instead.
    #[serde(default, skip_serializing_if = "is_false")]
    pub fac_may_override: bool,
    /// Choosing a seat visits it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub visit: bool,
    /// How long the decision is remembered. One of the five additions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memo: Option<Memo>,
}

fn one_u32() -> u32 {
    1
}

/// Who makes a choice.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Chooser {
    /// The seat running the ability.
    #[default]
    Me,
    /// Another seat.
    Seat(Expr),
    /// Every member of a set, each choosing for themself. The choice is a map from seat to
    /// answer.
    Each(Box<Set>),
    /// One collective choice for a team.
    Team(Expr),
    /// The Narrator.
    Fac,
    /// The seeded random source.
    Rand,
}

/// What a choice falls back to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Default {
    /// A seeded random choice.
    #[default]
    Rand,
    /// The first items in canonical order.
    First,
    /// Nothing: an optional pick is skipped, else the first items.
    None,
    /// A given value.
    Value(Expr),
}

/// Whether the Narrator writes a note when they say a judged ability is done: words of their own
/// that only they see, kept with the ability (the amendment to ADR 0007).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Note {
    /// They may write one, or leave it.
    #[default]
    Optional,
    /// They write one to say it's done.
    Required,
}

/// Adds the bare word `judge` to what a step can be.
#[cfg(feature = "json-schema")]
fn judge_alone(schema: &mut schemars::Schema) {
    let word = schemars::json_schema!({
        "description": "Has the Narrator judge it, who may write a note.",
        "type": "string",
        "const": "judge",
    });
    if let Some(steps) = schema.get_mut("oneOf").and_then(|of| of.as_array_mut()) {
        steps.push(word.to_value());
    }
}

impl Serialize for Step {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Judge {
                note: Note::Optional,
            } => serializer.serialize_str("judge"),
            step => Self::serialize(step, serializer),
        }
    }
}

impl<'de> Deserialize<'de> for Step {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(StepVisitor)
    }
}

/// Reads a step: the bare word `judge` as its defaults, and everything else as serde derives it.
struct StepVisitor;

impl<'de> serde::de::Visitor<'de> for StepVisitor {
    type Value = Step;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a step")
    }

    fn visit_str<E: serde::de::Error>(self, word: &str) -> Result<Step, E> {
        if word == "judge" {
            return Ok(Step::Judge {
                note: Note::default(),
            });
        }
        Step::deserialize(serde::de::value::StrDeserializer::<E>::new(word))
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Step, A::Error> {
        let step = Step::deserialize(serde::de::value::MapAccessDeserializer::new(&mut map))?;
        // A step is a map with one key, its name, as any other choice is.
        if map.next_key::<serde::de::IgnoredAny>()?.is_some() {
            return Err(serde::de::Error::invalid_length(2, &"a map with one key"));
        }
        Ok(step)
    }
}

/// The kind of prompt a choice shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum PromptKind {
    /// Choose among true options.
    #[default]
    Pick,
    /// Choose a false answer for a malfunctioning ability.
    FalseInfo,
    /// Choose an answer that may be true or false.
    Info,
    /// Decide whether something might happen.
    Might,
    /// Judge an answer.
    Judge,
    /// Write something.
    Author,
    /// Assign roles or seats.
    Assign,
}

/// How long a decision is remembered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Memo {
    /// Asked at every check.
    Check,
    /// Remembered for one resolution.
    Resolution,
    /// Remembered for the phase.
    Phase,
    /// Remembered for the game.
    Game,
}

/// An argument to a preset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(
    rename_all = "kebab-case",
    rename_all_fields = "kebab-case",
    deny_unknown_fields
)]
pub enum Arg {
    /// A value.
    Expr(Expr),
    /// A set.
    Set(Set),
    /// A condition.
    Cond(Cond),
    /// Steps.
    Steps(Vec<Step>),
}

fn is_default<T: std::default::Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_false(value: &bool) -> bool {
    !*value
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_zero(value: &u32) -> bool {
    *value == 0
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_one(value: &u32) -> bool {
    *value == 1
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_zero_i64(value: &i64) -> bool {
    *value == 0
}
