# 0104. New roles are made on the server, as ordinary packs

- Status: Accepted
- Date: 2026-12-28

## Context

The [game model](../design/game-model.md#3-extending-four-levels-and-builders) promises a form builder in milestone 2: pick a pattern, fill
in its settings, and play it. It needs no review, because it's data only. Until now a new role meant writing a pack's files by hand and
zipping them.

A role is little use without a game around it. A pack can use another's roles, but not its flow, its night order or its setups.

## Decision

- **Someone adds roles to a game that comes with the app.** What they get is a pack of their own: a copy of that game with one setup, and
  their roles in it. It says it's adapted from the game, under the same licence.
- **A role is a name, a card, a team and up to three patterns.** The patterns are ones from the pack authors' library, each with a few
  settings. `Pattern` in the new Apache-licensed crate `hushfire-maker` is the one list of them, and the app's form is generated from its type, so a pattern can't
  be added to one without the other.
- **One pattern a role acts with at night.** A role has one turn, and one question to be asked.
- **Where a role comes in the night follows from its pattern:** those who protect first, then those who attack after the game's own
  attackers, then those who learn.
- **The server makes the files, and the app checks and installs them as any other pack** ([ADR 0100](0100-installing-packs.md)). `POST /api/packs/make` takes
  the recipe and answers with a zip. Nothing is kept, so there's nothing new to secure, moderate or clean up, and someone who wants to go
  further can download the same zip and carry on by hand.
- **The recipe stays on the device it was filled in on,** and each release is a new major version, since any change can alter how a role
  plays.
- **"The Narrator decides" is one of the patterns.** A pack with it needs a Narrator.

## Consequences

- A made pack doesn't follow later changes to the game it came from. Making it again does.
- Only the two official games can be added to. A third has to be named in the crate.
- What an ability tells its holder is in English when the pattern needs words of its own, like the packs it starts from.
- Someone else in the space can't open a recipe to change it. They can make their own, or edit the files.

## Alternatives considered

- **Making the pack in the app.** It would work offline, but the server would check it again anyway, and the pattern library would add to
  every phone's download.
- **A pack that depends on the game and adds only roles.** Smaller and always up to date, but packs can't change another's night order
  or setups, and letting them would make every pack harder to reason about.
- **Presets in the ability language.** They have settings too, but nothing to say how a form should ask for them, or where in the night a
  role goes.
