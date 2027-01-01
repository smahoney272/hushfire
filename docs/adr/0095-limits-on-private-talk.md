# 0095. A setup's limits on private talk

- Status: Accepted
- Date: 2026-12-27

## Context

Players can talk in side rooms ([ADR 0091](0091-side-rooms.md)) and whisper to a neighbour ([ADR 0093](0093-whispers.md)). The
[design](../design/table.md#2-rooms-whispers-and-private-wakes) lets a setup limit how often and when, and lets the Narrator read
what's said if every player is told before the game starts.

## Decision

- **A setup says so with `private-talk`:** `side-rooms-a-day`, `side-room-seconds`, `not-while-voting` and `narrator-reads`. Each one
  is optional, and without any of them nothing is limited and nobody else reads.
- **Everyone is told in the lobby,** and again wherever they'd write. Only the setup can let the Narrator read. The
  Narrator can't turn it on themself, or partway through a game.
- **A talk counts for everyone who's in it once there are two.** Asking someone who doesn't come, or knocking without being let in,
  doesn't count. Someone with none left can't be asked in either, so everyone can tell. They can finish the talk they're in.
- **A side room closes when its time is up,** counted from when a second player comes in. Those inside are warned first, for as long
  as when everyone is called back to the table.
- **`not-while-voting` stops whispers and closes side rooms while a vote is open.** Private talks with the Narrator go on.
- **A Narrator who may read can only read.** They can't write in a side room or a whisper, and can act on what's said there as
  anywhere else.
- **In a game run by the rules, nobody reads.** `narrator-reads` does nothing there, because its host is a player.

## Consequences

- A setup's own channels ([ADR 0090](0090-turning-channels-off.md)) had never counted in play, because the board built its rules from
  the pack alone. It now builds them from the setup too.
- How many talks each player has had is kept with the room's side rooms, and is forgotten if the server restarts.
- Changing a setup's limits makes a minor release, as its channels do.

## Alternatives considered

- **Limits the Narrator sets.** Players should know them before they join in, and a Narrator can already turn side rooms off or call
  everyone back.
- **Counting the day's talks by minutes.** It needs a running clock on every screen, and is harder to plan around.
