# 0025. Free text in prompts

- Status: Accepted
- Date: 2026-12-18

## Context

[ADR 0019](0019-screen-format.md) gives prompts four kinds: choose seats, choose options, yes or no,
and acknowledge. Three upcoming needs were checked against them: the Narrator's tools, secret
simultaneous choices and countdowns, and the Narrator-judged ability
([game-model section 3](../design/game-model.md#3-extending-four-levels-and-builders)).

The four kinds cover almost all of it. E10's choices, polls, games of chance and countdowns are
choices each seat makes privately. E7's verdicts are yes or no, its claims and secret words picked
from a list are options, and its counters are buttons. `M1-3`'s ability is pack text, and it's
resolved by an acknowledgement with picks where the ability needs them.

Nothing covers **words of the Narrator's own**: a free-form note, invented information, a secret
word they make up, statements for a player, or a record of how they judged an ability. No prompt
kind takes typed words, no answer holds them, and a screen can't show free text at all: a view
names a stored text only by its identifier.

Free text isn't like other answers. It stays out of the log, so it can be deleted on schedule
([engine section 8](../design/engine.md#8-storage-and-retention)). And words one person writes and
another reads are a private message, which must be reportable
([safety section 4](../design/safety.md#4-reports)), between adults and minors above all
([safety section 6](../design/safety.md#6-voice-and-video)). Reports for text come with text chat
(`TXT1`).

## Decision

- **A fifth prompt kind, `write`,** asks for words, up to a most number of characters. A screen
  answers with the words.
- **The authority keeps the words outside the log** and sends the module a reference to them.
  Until an authority can keep them, it refuses written words with the reason `text-not-kept`, and
  passing still counts. E7 adds the keeping.
- **A view names written words by reference.** A `write` prompt's answer as it stands is the stored
  text's identifier.
- **The words come beside the view.** Each update carries the words of exactly the stored texts that
  viewer's own view and new story lines mention, and nothing else. A text that's no longer kept is
  left out, and the screen says so.
- **Only the Narrator is asked to write, for now.** The engine drops a `write` prompt a module offers
  a seat. Asking players to write, and showing a player the Narrator's words online, wait for the
  report path in `TXT1`.
- **The screen format becomes version 2,** because adding a prompt kind raises it
  ([screen format section 4](../design/screen-format.md#4-versions)).

## Consequences

- E7 and `M1-3` can ask the Narrator for words through the general prompts, so a new pack needs no
  new screen code for them.
- Leaks are checked in one place: who receives a text's words is decided only by what their own
  view mentions.
- Screens on version 1 are asked to update. Nothing is released yet, so this costs nothing now.
- E7 has to build where the words are kept: the server's database, with the retention rules for
  free text, and the board's own storage in person.
- E7's private Narrator channel is better built as a channel
  ([ADR 0016](0016-pack-defined-channels.md)) with `TXT1`'s reports than as prompts. At a real
  table the Narrator speaks, and records with `write`.

## Alternatives considered

- **No free text in the format.** E7 and `M1-3` record verdicts without the words, and free text
  waits for text chat and the Narrator's notes (`TBL2`). Nothing to build now, but the Narrator's
  words never reach the reveal, and the version change comes later, after release.
- **Words sent inline in the view.** Simpler for screens, but the engine never holds the words, and
  a view would carry text that has to be deletable.
- **Narrator forms outside the prompts,** as the board's corrections are. No new kind, but a module
  couldn't ask for words, and online rooms would need a new message for each form.
- **Letting players write now.** Covers wishes and player-designed abilities, but a player's words
  would reach the Narrator before anyone can report them.
