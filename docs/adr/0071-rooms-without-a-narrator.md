# 0071. Rooms without a Narrator

- Status: Accepted
- Date: 2026-12-26

## Context

The board can play a game by the rules alone ([ADR 0070](0070-games-without-a-narrator.md)). An online room still needed someone who
sees everything. [Engine section 2](../design/engine.md#2-who-runs-the-game) describes a host instead: a player who looks after the
table and learns nothing extra.

## Decision

- **Whoever opens a room chooses,** where the game allows both. It stays that way for the life of the room.
- **The host is one of the players.** They have a seat, count towards the player limits, and are sent what their seat is sent.
  The server never makes a Narrator's view for such a room, and there's no private line to a Narrator in its chat.
- **A host can** start, pause, carry on, give the day another minute, end the game early, lock and close the room,
  and pass hosting on. Once a player has been shown to everyone as gone, the host can take them out or give someone waiting their
  seat.
- **Nothing about who's connected shows at night.** A host who tries to take someone out then gets the same refusal whether or not that
  player is there, and the number it takes to pause doesn't move. Otherwise the host, who's playing, could learn who's awake.
- **Someone else hosts when the host has been gone 30 seconds** during a game: the next player round the table who's connected. The
  old host keeps their seat, and doesn't host again when they come back. Hosting shows nothing hidden, so anyone
  can be passed it, even in a space where they can't open rooms. At night this waits for the morning.
- **The players can pause by themselves.** It takes more than half of those shown as connected, and so does carrying on. Each
  player can ask to pause three times a game. Everyone sees who has asked, so nobody can hide behind it.
- **It pauses by itself** when every player has been gone 30 seconds.
- **Newcomers wait** for the next game, or for a gone player's seat. Dealing someone in takes a Narrator's judgement.

## Consequences

- Nobody can correct a mistake in such a game, or go back. A moderator still can't either.
- A game ended early has no winner. It's kept like any other game that was left.
- The asks to pause are forgotten if the server restarts, along with how many each player has used.
- A room can't change between the two. People who want the other kind open another room.

## Alternatives considered

- **A host without a seat.** They'd have nothing to do for most of the game, and it would need one more person.
- **Switching in the lobby.** It would move people between running and playing, with rules for notes, mutes
  and co-Narrators. Opening another room takes seconds, and this can be added later.
- **Asking to pause in secret.** People would trust it less, and one person could stop the game again and again unseen.
- **Giving hosting back to whoever had it.** It would change hands each time a weak connection dropped.
