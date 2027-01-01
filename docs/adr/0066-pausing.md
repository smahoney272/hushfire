# 0066. Pausing a game

- Status: Accepted
- Date: 2026-12-26

## Context

A Narrator could pause the day's timer and nothing else, so players could still answer and vote. Online, when the Narrator lost
connection, timers ran out and moved the game on with nobody to run it.
[Engine section 7](../design/engine.md#7-disconnects-pauses-and-handover) asks for a pause at any time, and one that
starts by itself when the Narrator drops out.

## Decision

- **A pause is in the log,** as an input and an event everyone sees, with why: someone asked, or the Narrator is away. A replay, a
  restart and another device all find the game paused.
- **A paused game takes only corrections.** Answers, moving on and timers are refused until it's resumed. Mistakes are often
  why a table stops.
- **Every timer stops, and gets back the time it had.** One the Narrator had paused by itself stays paused.
- **Going back never pauses or resumes a game,** and doesn't move its timers unless what's undone did. Otherwise every player
  could see that something hidden had been corrected.
- **An online game pauses after its Narrator has been gone for 30 seconds.** It's longer than the 10 seconds before others are
  shown as away, so looking at another app doesn't stop the game.
- **It stays paused until the Narrator says to carry on,** even once they're back, so they can find their place first.
- **Text chat stays open.** People need a way to talk about why the game has stopped.

## Consequences

- An in-person game can be paused too. It never pauses by itself, since the Narrator's device is the game.
- If the Narrator never comes back, the game stays paused until co-Narrators and handover arrive.
- Games without a Narrator will need players to vote to pause. That comes with automation (`AUT1`).

## Alternatives considered

- **Pausing each timer with the events there were.** Nothing new in the log, but answers would still count, and nobody would be
  told why.
- **Keeping the pause in the server only.** Less engine work, but a restart would lose it, and in-person games couldn't have it.
- **Resuming when the Narrator reconnects.** One tap fewer, but a timer could run out before they've read what happened.
