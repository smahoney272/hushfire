# 0153. Replays: stepping through a game that's over

- Status: Accepted
- Date: 2026-12-30

## Context

[community.md section 6](../design/community.md#6-history-and-stats) promises a replay that steps through a finished game from any player's point of view. A [recap](0152-recaps.md) already keeps
a copy of the log, and says who was who and what happened. What it can't say is what someone knew when they made a choice.

## Decision

- **A replay is a list of moments:** what everyone was told, the table if it changed, what each player was told privately beside the truth, what was done in secret, and how everyone really was.
- **It says nothing the recap doesn't, only when.** It's built from the truth by the reveal's own rules ([ADR 0079](0079-the-end-of-game-reveal.md)) and exists only once the reveal has been shown.
  What players could do, how long they had and why the game was paused aren't in it, as those can say who had longer to answer
  ([ADR 0076](0076-extra-time-for-a-player.md)). Nor is anything that was undone, or that anyone wrote.
- **How everyone really was waits until every role is given out,** so it doesn't show a deal that was changed.
- **Whoever can open a recap can step through the game.** The server works the moments out from the log it kept, and never sends the log.
- **All the sides come at once,** as the game's over and there's nothing left to hide between them. The browser shows one: what the table saw, how it really was, or what one player knew then.
  From a player's side, what they were told isn't marked as true or false.

## Consequences

- Switching sides is instant, and needs nothing more from the server.
- A new kind of thing the reveal shows has to be added to the moments too. A test checks that what players were told is the same in both.
- Building one takes longer than a recap, as every moment is worked out. It's done away from the threads that answer everyone else, and only when someone asks to step through a game.

## Alternatives considered

- **Sending each player's own screen at each moment.** It'd be exact, but their screen says how long they had to answer.
- **Sending the log and replaying it in the browser.** It would need no work from the server, but the log has things players never see.
