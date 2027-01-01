# 0076. Extra time for a player

- Status: Accepted
- Date: 2026-12-26

## Context

Some people need longer to read a prompt and answer it: people using a screen reader or a switch, for example. [ADR 0005](0005-accessibility.md)
promises that the Narrator or host can give a player extra time. But timers are public ([ADR 0030](0030-module-timers.md)). A night timer that ran longer
only when that player acts would tell the table which step is theirs, and a private one would leave everyone waiting after theirs ran out.

## Decision

- **Every timer for answering gets longer, for everyone,** by as much as whoever needs the most. That covers reading a role, night steps, last shots, votes and countdowns to point. It's the same whether that player has anything to do, so it gives nothing away. Discussions don't change: the host can give those more time.
- **Who has it is private.** The player is told, and the Narrator sees it. The rest only see that timers are longer.
- **It's a share of the time,** up to ten times as long, which is what WCAG 2.2 asks of time limits people can adjust.
- **The Narrator gives it, or the host** of a game the rules run. It counts from the next timer and lasts the rest of the game.
- **It stays when the player dies.** If the timers went back, everyone would know who it was.

## Consequences

- The whole table waits longer where players use all their time. That's the price of not pointing at anyone.
- It's given for each game. Asking for it once, in a player's own settings, can build on this.
- In a game with a host, the host knows who they gave it to, because someone has to arrange it.
- Someone who takes over a player's seat keeps the extra time, until the Narrator or host changes it.

## Alternatives considered

- **A private, longer deadline for one player.** The step would stay open after everyone else's time was up, which shows whose step it is.
- **Only giving more time when asked.** That's a second thing to do against the clock, for the person who has least time.
