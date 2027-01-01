# 0032. The night runs the game's own rules

- Status: Accepted
- Date: 2026-12-19

## Context

Some rules belong to the game rather than to any character, and need the Narrator to decide
something at night. _Long Night_'s Feverling and Powder-keg rule is the first: on the night after
the Feverling dies, the Narrator decides whether a living thrall gains the Powder-keg's ability,
and which one. We chose this over leaving the rule as text, or giving the ability to the wisp
automatically.

A pack writes such a rule as one of its `game-abilities` ([ADR 0020](0020-abilities-in-packs.md)).
The engine runs a game ability when its trigger fires, but only a seat's night turn or day action
asks the Narrator anything. A game ability fired at a phase boundary or by an event uses its
defaults, so the Narrator never sees the choice. The night order wakes seats by role, and a rule
has no seat to wake.

## Decision

- **The night order's settings gain `rules`:** a list of the game's own abilities. The night runs
  them as the game's own turns, in the order listed, as its last slot closes, after that slot's
  steps.
- **What a rule asks, it asks the Narrator.** A `pick` by its holder goes to the Narrator, since
  the game has no seat. With `narrator-choices: ask`, the slot waits for the answer, as it does for
  any of the Narrator's choices. With `defaults`, the rule uses its defaults.
- **Nobody wakes for a rule, and the night's slots don't change.** The public night order is the
  same whether or not a rule does anything. If it was different, a rule that acts only after some
  event would tell the table that the event happened.
- **What a rule tells players comes out at dawn,** with the rest of the night's news.
- **A rule is an `act` ability for the night, held by the game.** That keeps it from also firing
  by itself at a phase boundary. The pack doesn't load if a listed rule isn't one of its
  `game-abilities`, can't be used at night, or asks for more than a night turn may.
- **The engine gains one way to fire:** the game's turn with one of its abilities.
- **A night with no slots runs no rules.** A rule whose condition still holds runs on the next
  night that has slots.

## Consequences

- The Feverling and Powder-keg rule is a game ability that _Long Night_'s night lists. Night
  settings are part of a pack's shared plan, so every setup's night runs it. It does nothing unless
  the Feverling has died, which can't happen in _Low Tide_, so _Low Tide_ plays as before.
- A rule can't change the night's shape or wake anyone. A rule that needs a player to answer would
  need a step of its own, which waits for a pack that needs one.
- The Narrator's screen words a rule's question as the game's, not a seat's.
- Settings without `rules` parse and play as before. A pack that lists rules can't be read by an
  engine without them, which refuses the unknown setting rather than ignoring it.

## Alternatives considered

- **A step for a rule, in a slot of its own.** It would fit how the night is laid out. But a slot
  that appears only when the rule acts tells the table it did, and one that's always there gives
  every phone an empty slot each night.
- **Running rules when the night begins.** There's no open slot then for the Narrator's answer to
  hold up, so the night order would need a waiting state of its own.
- **A setting in the setup file instead of the pack's plan.** Setups can add phases and exits
  ([ADR 0031](0031-setups-add-to-the-plan.md)), but not change a shared phase's settings. That
  would be a larger change to the setup format, for a rule that does nothing where its characters
  aren't dealt.
