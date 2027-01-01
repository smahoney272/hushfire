# 0007. The ability language, version 1

- Status: Accepted
- Date: 2026-12-16
- Amended: 2026-12-19 (the `judge` statement, for abilities the Narrator carries out)
- Amended: 2026-12-20 (the Narrator's note on a judged ability)
- Amended: 2026-12-21 (hidden kills and `reveal-deaths`, from ADR 0040)
- Amended: 2026-12-21 (a seat lied to, from ADR 0041)

## Context

Packs, the engine and the role builders all depend on the language abilities are written in. We
drafted a vocabulary and tested it on paper against 140 patterns. Work can't run in parallel on a
language that keeps changing, but freezing one that has never been built is a risk.

## Decision

- **Version 1 is the mapping's 43 parts and 12 constructs, plus its five additions:** remembered
  decisions, an entry policy for roles that arrive mid-game, context for borrowed abilities, a
  declared signature on every ability, and falsifiers for each kind of fact.
- **It freezes after a spike** that builds every part and about 20 presets between them using all
  of it. Fixes found by the spike go in first. After that, a change to the language needs an ADR.
- **Every ability finishes.** There are no open-ended loops or recursion.
- **`judge` joins version 1 (amended 2026-12-19).** It's the one statement a Narrator-judged
  ability needs (milestone 1's builder, [game-model section 3](../design/game-model.md#3-extending-four-levels-and-builders)):
  - The Narrator carries out what the ability's words say, then says it's done. The words are the
    ability's pack text. The abilities' own `pick` statements ask for any choices first.
  - `judge` is allowed only in `act` and `phase` abilities, which a seat's turn or action runs.
    Those are the only places the Narrator is asked. Anywhere else, the pack doesn't load.
  - An ability that uses `judge` needs a Narrator, and pack listings say so, as they do for
    `requires-facilitator`. With no Narrator to ask, `judge` passes and the ability goes on.
  - A malfunctioning holder's `judge` follows the ability's `on-malf`, like any other effect.
  - The canonical form keeps its version number. An engine that doesn't know `judge` refuses a
    pack that uses it, rather than playing it differently.
- **`judge` takes a note (amended 2026-12-20).** `judge: { note: optional | required }`, optional
  by default, so a bare `judge` still means what it did and is still written that way:
  - As the Narrator says the ability is done, a text box takes their note of what they did, such
    as a question a player asked and the answer they gave. With `note: required`, the note is how
    they say it's done. With `note: optional`, they can say it's done without one.
  - The words are kept outside the log, like every free text
    ([ADR 0025](0025-free-text-in-prompts.md)), and the module that asked keeps a reference with
    the ability and its holder. Only the Narrator sees it: their story log is the only one it's
    in, so theirs is the only screen sent the words.
  - What the ability does is unchanged: the note is the Narrator's record, never an input to the
    ability. With no Narrator to ask, `judge` passes as before, note or not.
- **Hidden kills and `reveal-deaths` (amended 2026-12-21),** as
  [ADR 0040](0040-shown-alive-and-hidden-deaths.md) decided:
  - `kill` takes `hidden: true`, and with it `victim: not-told | told`, `not-told` by default. The
    truth records the death, and a `hidden-death` fact on the victim keeps the table from being
    told. A victim not told plays on and its abilities malfunction. One told learns it privately,
    and its abilities act as a dead holder's do.
  - `reveal-deaths`, with an optional set `of` seats, clears that fact, so the modules announce
    the deaths as any other and raise `death-told`. Putting a hidden-dead seat to death, such as
    by execution, reveals its death too, and the truth keeps the first one.
  - Both are presets (`secret-strike`, `reveal-the-hidden`), so the presets still cover every part.
- **A seat lied to (amended 2026-12-21),** as [ADR 0041](0041-two-narrators-as-a-game-rule.md)
  decided: while a seat has the `lied-to` fact, whatever its abilities `tell` it is false, chosen
  through the malfunction path as a malfunctioning ability's would be. Its abilities' other effects
  work. A module sets the fact, so the language gains no part.
- **Chains between abilities stop at a fixed, deterministic limit.** The Narrator decides what
  happens next. Without a Narrator, what has already happened stands and the game carries on. The
  stop is logged and shown in the reveal, and players aren't told during the game.

## Consequences

- Roles aren't written in bulk until the spike is finished.
- A chain stopped in an automated game can leave an odd-looking result.
- The load-time check for trigger cycles and the runtime limit are both needed for the builders'
  "no review" promise.

## Alternatives considered

- **Freeze now.** Work could start in parallel sooner, on a language tested only on paper.
- **Leave it open through milestone 1.** More flexible, but parallel work would keep breaking.
- **Undo a whole runaway chain.** Tidier, but it would also remove the event that started it.
