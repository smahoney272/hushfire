//! The screen format as TypeScript, generated from the Rust types with `ts-rs`.
//!
//! Enabled by the `ts` feature, which nothing that ships turns on. `packages/engine` holds the
//! result, and CI fails if it's out of date.

use std::any::TypeId;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ts_rs::{Config, TS, TypeVisitor};

use super::SCREEN_FORMAT;
use super::message::{FromScreen, ToScreen};
use super::moments::Moment;

/// Every type the messages use, and a finished game's moments, by name, as a module of TypeScript declarations.
#[must_use]
pub fn types() -> String {
    let mut declarations = Declarations::default();
    declarations.add::<FromScreen>();
    declarations.add::<ToScreen>();
    declarations.add::<Moment>();
    format!(
        "/**\n * The version of the screen format. The older side of a connection updates.\n */\n\
         export const SCREEN_FORMAT = {SCREEN_FORMAT};\n{declarations}"
    )
}

/// TypeScript declarations for a set of types and everything they use, in name order.
#[derive(Default)]
pub struct Declarations {
    config: Config,
    /// By type, not name: a `Box<View>` has the name `View` but declares nothing.
    seen: BTreeSet<TypeId>,
    by_name: BTreeMap<String, String>,
}

impl fmt::Debug for Declarations {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.by_name.keys()).finish()
    }
}

impl Declarations {
    /// Adds a type and everything it uses.
    pub fn add<T: TS + 'static + ?Sized>(&mut self) {
        self.visit::<T>();
    }
}

impl fmt::Display for Declarations {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.by_name
            .values()
            .try_for_each(|declaration| write!(f, "\n{declaration}\n"))
    }
}

impl TypeVisitor for Declarations {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        // Every type is visited for what it depends on, but only named ones are declared.
        if !self.seen.insert(TypeId::of::<T>()) {
            return;
        }
        if T::output_path().is_some() {
            let name = T::name(&self.config);
            let docs = T::docs().unwrap_or_default();
            let declaration = T::decl(&self.config);
            self.by_name
                .insert(name, format!("{docs}export {declaration}"));
        }
        T::visit_dependencies(self);
        T::visit_generics(self);
    }
}

#[cfg(test)]
mod tests {
    use super::super::message::ViewUpdate;
    use super::*;

    /// `ts-rs` lists what a type depends on in an order that changes between builds.
    #[test]
    fn a_type_is_declared_whichever_way_its_reached_first() {
        for boxed_first in [true, false] {
            let mut declarations = Declarations::default();
            if boxed_first {
                declarations.visit::<Box<ViewUpdate>>();
            }
            declarations.visit::<ViewUpdate>();
            declarations.visit::<Box<ViewUpdate>>();
            assert!(declarations.by_name.contains_key("ViewUpdate"));
        }
    }
}
