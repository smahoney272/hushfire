# 0105. A script is a calculation

- Status: Accepted
- Date: 2026-12-28

## Context

[ADR 0018](0018-pack-scripting-language.md) chose Rhai for what the ability language can't express, and had scripts reach the game through
host calls that mirror the language: some read, through appearance and knowledge, and some ask for effects.

Building it showed what that would take. Each host call is another way in that has to respect lenses, malfunction, protection, visibility and
the Narrator's decisions, and has to be kept in step with the language for good. A `pick` nobody has answered stops an ability, which then
runs again from the start, so a script would have to be stopped and rerun halfway. And the checks at load, such as whether an ability can
set itself off, would see nothing inside a script.

Adding Rhai to the engine also takes it past the 4 MB the app can keep offline, which phones need for games played in person.

## Decision

- **A script is given values and answers with one.** It's a value expression in the language, `script`, beside `table` and `op`. It can't read the game,
  ask for anything or do anything. The ability reads its inputs, through the usual lenses, and the ability acts on the answer.
- **This replaces ADR 0018's host calls.** The rest of it stands: Rhai, the limits, and our own error messages.
- **Randomness isn't given to scripts.** A script answers with the choices, and `pick` chooses. Then a Narrator can make the choice instead, as with
  any other.
- **Scripts can call only the functions on a list** in `language/script/sandbox.rs`. Anything else is refused when the pack compiles. The packages behind
  them are chosen one by one, because Rhai's core package can put the server to sleep.
- **The limits are fixed for now:** 20,000 operations a run, 200 runs a resolution, and sizes to match. They count work and not time, so every machine stops at
  the same place.
- **A script that fails gives the ability's `otherwise`, and the game carries on.** The log says which script, where and why. Only the Narrator
  and the reveal show it. The entry has no text from the script, since the log never holds any.
- **Only servers run scripts.** They need the engine's `scripts` feature, which the build for phones leaves off. A phone can still load, show and word a game with scripts, and
  refuses to run one itself.
- **`agg: list` joins the language,** so an ability can hand a script something about every player.
- **An operator adds packs with scripts,** as [ADR 0100](0100-installing-packs.md) says, and the console shows them every script. A space that chooses one asks for it, and an operator adds it for that space or says why not. Each new version with scripts is read again.

## Consequences

- Nothing a script does can leak what its ability couldn't already read, and nothing new has to be checked for that.
- A turn order or a whole bidding round is still built from the language's parts, with a script for the sums. A mechanic that needs a new kind of prompt or phase needs a
  module, in a release.
- Someone can't play a game with scripts in person on one phone without a connection.
- Rhai decides what a script means, so a new version of it could change a game that's being played. It's updated on purpose, like the engine's own rules, and never optimises what's
  written.
- Rhai and what it brings are 12 more crates for the server, all under licences this repository accepts.

## Alternatives considered

- **Host calls, as ADR 0018 had it.** More can be written in one place, but every call is a second way to do something the language does already, and each would need its own proof that
  it can't leak.
- **A second, larger engine that phones fetch for games with scripts.** It would let them be played offline. It doubles how long the engine takes to build and check, for games nobody has
  written yet. It can be added without changing any pack.
- **Raising the size limit.** Everyone would download it, on their first visit, for the few games that use it.
