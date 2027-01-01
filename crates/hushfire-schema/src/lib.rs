//! Hushfire pack compiler.
//!
//! Compiles game packs written in YAML into the canonical JSON form the engine reads, with a
//! fingerprint, and checks their phase plans ([ADR 0009](../../../docs/adr/0009-pack-format.md)).
//!
//! # How the pieces fit
//!
//! - Authors write the files described in [`source`], in the safe YAML subset of [`yaml`].
//! - [`compile`](compile::compile) reads them, fills in defaults, resolves references, pins
//!   dependencies and checks the phase plan, returning every problem it finds as a
//!   [`Diagnostic`](diagnostic::Diagnostic) with its file and place.
//! - A pack that compiles becomes a [`CompiledPack`](pack::CompiledPack), written as
//!   [`canonical`] JSON with a [`Fingerprint`](canonical::Fingerprint). Everything after
//!   the compiler reads only that form.
//! - [`release`] compares two versions of a pack and refuses a version number that understates
//!   what changed ([ADR 0011](../../../docs/adr/0011-pack-versioning.md)).
//!
//! The crate is pure: it reads no files and keeps no clock. Callers pass the pack's files in.

pub mod canonical;
pub mod changes;
pub mod compile;
#[cfg(feature = "json-schema")]
pub mod describe;
pub mod diagnostic;
pub mod modifier;
pub mod narrator;
pub mod pack;
pub mod release;
pub mod source;
mod text;
pub mod yaml;
