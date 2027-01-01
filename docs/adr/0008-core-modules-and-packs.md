# 0008. Core, standard library and packs

- Status: Accepted
- Date: 2026-12-16

## Context

The engine must run many kinds of game without a release for each one. Work also has to be
splittable, so that one person can build voting while another builds night order. Both depend on
where the lines are drawn.

## Decision

- **The core** (`hushfire-engine`) holds generic pieces that know nothing about social deduction:
  seats, cards, counters, markers, phases, votes, channels, knowledge, the log and seeded
  randomness.
- **The standard library** (`hushfire-stdlib`) holds modules: whole mechanics such as night order
  or nominate-and-vote, written in Rust and licensed Apache-2.0 like the engine.
- **Modules meet only through published events, queries and calls,** never each other's internals.
- **Packs describe their flow as a phase plan** in data: phases, the modules in each, repeats and
  interruptions. The plan is checked on install, including that every phase can end.
- Packs can script mechanics the library lacks, and popular ones are promoted into it.

## Consequences

- Modules can be built and tested in parallel once the interface between them exists.
- The Narrator tools, accessibility and UI for a mechanic work the same in every pack.
- A new module needs a release.
- Anyone can build on the modules, including in closed products.
- The phase plan is a public format, so changing it later needs an ADR and a migration.

## Alternatives considered

- **Modules as scripts in packs.** No release needed, but slower, harder to test, and dependent on
  a scripting choice that hasn't been made.
- **Ready-made flows only.** Simpler for packs, but every unusual game would need new Rust code.
- **Scripted flows.** Most flexible, but even a simple game would need a script and a review.
- **AGPL for the standard library.** Changes would be shared, but the open engine would be far
  less useful on its own.
