# 0009. Packs are YAML compiled to canonical JSON

- Status: Accepted
- Date: 2026-12-16

## Context

People write packs by hand and with builders, while the engine, server and wire protocol need one
exact, comparable form. Details are in [game-model section 8](../design/game-model.md#8-pack-files).

## Decision

- **Authors write YAML,** in a safe subset with no implicit type guessing. JSON is accepted too.
- **Installing a pack compiles it** to one canonical JSON form, with defaults filled in,
  references resolved, dependencies pinned and a fingerprint.
- **Everything after the compiler sees only the canonical form.** Builders save it directly.
- **The schema is generated from the Rust types,** so the two can't drift.

## Consequences

- Two spellings of the same pack give the same fingerprint.
- The canonical form is a public format. Changing it needs an ADR and a migration.
- Comments in the YAML are lost in the compiled form, so authors keep their source files.

## Alternatives considered

- **JSON only.** One format, but unpleasant to write by hand and without comments.
- **YAML throughout.** Nothing to compile, but many spellings of the same thing and slower, riskier
  parsing on every client.
