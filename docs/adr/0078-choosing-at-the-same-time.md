# 0078. Choosing at the same time

- Status: Accepted
- Date: 2026-12-26

## Context

An ordered night opens a slot for each role in turn. Online that's mostly waiting: with a 30-second timer, three roles take a minute and a half, even where the order
doesn't matter to anyone choosing. The design asks for steps that don't affect each other to collect choices together, and for a test that the result is the same as one at a time.

## Decision

- **Neighbouring slots become one when it's safe.** Nothing the first slot's steps do may change who wakes for the second, what they're asked, or what they know as they choose.
- **The steps still resolve one after another, in the pack's order.** Only collecting the choices is shared.
- **What's safe is worked out from the abilities, with a short list of what's allowed.** A step may kill (if deaths are told at dawn), mark seats, and tell its own holder
  something. A later step's holder must be asked nothing, or to choose a seat or from a fixed list, with no condition first. Anything else keeps its own slot. So does every
  step in a pack where an ability reacts by doing more than that, or hands out copies of abilities.
- **Only the pack, the settings and public facts decide,** never the game. So the shape of the night still tells nobody anything ([ADR 0013](0013-release-points.md)).
- **It's on in games the rules run and off with a Narrator.** At a real table the Narrator calls one role at a time. Online, the Narrator can turn it on or off from the next night, and
  everyone is told.

## Consequences

- Folk Werewolf's night with no Narrator takes 30 seconds rather than 90.
- Someone woken with others learns their result when the shared slot ends, not while the others are still choosing.
- A pack author doesn't have to declare anything, and a new kind of effect is taken to be unsafe until it's added to the list.
- When nobody chooses, a random default is drawn from a different point in the random stream, so it can differ from one at a time. The chances are the same.

## Alternatives considered

- **Pack authors declare what's safe.** They'd get it wrong, and a wrong declaration changes who wins.
- **Work out exactly what each ability reads and changes.** More steps could share, but the list covers the common games, and it can grow.
- **Simultaneous nights for every game.** Packs can already choose those, and they resolve by tier, which changes the game.
