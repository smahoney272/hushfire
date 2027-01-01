# 0081. Player states

- Status: Accepted
- Date: 2026-12-26

## Context

[Game model section 7a](../design/game-model.md#7a-player-states-and-what-they-allow) says that being silenced, jailed or anything else a game invents is a state, and that a state says what
a player can do. Living and dead already work that way: what the dead can do is set by the vote's settings ([voting.md](../design/voting.md)), by who writes in each channel
([ADR 0063](0063-text-chat.md)) and by which abilities work while dead ([ADR 0040](0040-shown-alive-and-hidden-deaths.md)). Nothing covers a state that comes and goes.

## Decision

- **A pack declares its states, and what each takes away:** writing in channels, voting, nominating or being nominated. A state only takes away. What someone may do otherwise stays where it's set now,
  so two settings never disagree about it.
- **A state is always public.** It's a fact about a seat that's announced to everyone, and what it takes away is decided from what was announced, never from the truth. A refusal therefore tells
  nobody anything new. Something secret, such as a vote that quietly doesn't count, stays an ability's effect.
- **Abilities and the Narrator both set them.** An ability announces the fact `state-<id>`, true or false, with the effects it already has. The Narrator does it from a player's corrections, as with a death, and can go back over it.
  It lasts until one of them lifts it.
- **Nothing takes away a player's own line to the Narrator.** They may need it to ask for help.
- **A pack that declares none gets two:** silenced, who can't write, and voteless, who can't vote or nominate. So every Narrator has them. A pack that declares any gets only its own.
- **A vote that's already open keeps the voters it opened with,** as it does when an ability changes who may vote.

## Consequences

- The table shows a state beside the player's name in words, for everyone.
- "More than half of the living" still counts someone who can't vote, as it does when an ability bars them.
- States that stop abilities came later, with care that being skipped at night doesn't show ([ADR 0083](0083-states-that-stop-abilities.md)).
- Voice will use the same setting as writing when it's built (`VOI1`).

## Alternatives considered

- **Making living and dead ordinary states too.** One idea instead of two, but every pack's vote and channel settings would move, for nothing players would notice.
- **States with an end of their own,** such as "until dawn". Abilities can lift a state when they like, and a Narrator can untick it, so it can wait until a pack needs it.
- **Private states.** Whatever the app refuses or leaves out would have to pretend, as hidden deaths do. An ability can already do each of these quietly.
