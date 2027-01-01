# 0019. What a screen receives

- Status: Accepted. Amended by [0025](0025-free-text-in-prompts.md), which adds a fifth prompt kind,
  `write`.
- Date: 2026-12-16

## Context

The in-person board and the online room are built in parallel, by separate threads, on one format.
The engine's projections are correct but raw: phases, seats, known facts and visible events. Nothing
in them says who is alive or what a player is being asked to do. Installed apps also keep running
old versions, and in person the Narrator's device, not the server, produces what phones receive.
Details are in [screen-format.md](../design/screen-format.md).

## Decision

- **The engine builds a ready-to-draw view,** and screens only draw it. Every viewer gets the same
  public table. Players also get a private section, and the Narrator gets the truth.
- **A player's view is built only from their projection** and the game's public settings, never from
  the game state.
- **Prompts say what a viewer can do,** in four general kinds (choose seats, choose options, yes or
  no, acknowledge), each labelled with its mechanic. A screen answers with the prompt's id, and the
  authority turns that into a command.
- **Each update carries the whole view and only the new story log lines.** It's sent only when that
  viewer's own view changes, and numbered on that viewer's own timeline.
- **The format has one version number.** Additions don't raise it. When two sides differ, the older
  one updates.
- **TypeScript types are generated with `ts-rs`,** committed, and checked in CI.

## Consequences

- Both screens show the same thing, and leaks are tested in one place, before anything is sent.
- A new pack is playable on every screen without new screen code. The general prompts have to stay
  good enough to play with.
- Every module has to describe itself for screens, so the module interface grows, and item 12 has to
  be built before the two screens start.
- Views are repeated in full, which costs bandwidth. It's measured against the target in the
  overview's decision 3.
- A breaking change makes people update. In person the Narrator chooses when, and phones that need
  the newer version wait.
- `ts-rs` (MIT) becomes a dependency used only to generate types.

## Alternatives considered

- **Send the raw projection.** Least engine work, but each screen would work out the game for
  itself, and the two could disagree.
- **Send the raw projection with a shared TypeScript library.** Simple screens, but game logic
  outside Rust and its visibility tests.
- **A prompt type for each mechanic.** Every prompt could look special, but a new mechanic would do
  nothing until each screen supported it.
- **Send everything every time,** or **only differences.** The first repeats a story log that keeps
  growing. With the second, one missed change leaves a screen quietly wrong.
- **No version number,** or **supporting several at once.** The first breaks old apps in confusing
  ways. The second means testing every old version for leaks.
- **`specta` or `tsify`.** `specta`'s version 2 is still a release candidate. `tsify` is tied to
  WebAssembly, and the server needs the same types.
