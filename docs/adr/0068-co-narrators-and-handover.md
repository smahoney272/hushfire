# 0068. Co-Narrators and handover

- Status: Accepted
- Date: 2026-12-26

## Context

A room had one Narrator, whoever opened it. If they had to go, the game stayed paused for good.
[Engine section 7](../design/engine.md#7-disconnects-pauses-and-handover) wants several Narrators with the full view, one of whom
leads, and a way to pass the game on.

## Decision

- **A room has one lead and up to three co-Narrators.** All of them see everything, read all the chat, and can answer, correct,
  pause, seat people and mute them. The first answer wins, as it does with two devices. The others are told who did
  the last thing.
- **The lead alone** can go back, start a game, close or lock the room, arrange the lobby, choose co-Narrators and hand over.
- **The lead makes a co-Narrator** of anyone in the lobby, or of someone without a seat during a game. Someone who's playing can't
  become one, because they'd see everything and still have a seat. A co-Narrator can stop at any time.
- **The lead can hand over** to anyone who's connected. A player who takes the lead gives up their seat, which can then
  be given to someone else ([ADR 0067](0067-replacing-a-player.md)). Whoever led becomes a co-Narrator.
- **A co-Narrator can take over** once the lead has been gone for 30 seconds, the same time after which a game with nobody to run
  it pauses ([ADR 0066](0066-pausing.md)). It pauses only when none of them is connected.
- **In a space or group, the lead has to be allowed to run games there.** Co-Narrators don't, so that someone who's learning can
  help.
- **Everyone is told who runs the game,** and when the lead changes. Only those who run it are told which of them did what.
- **Every change goes in the audit log,** with who made it.
- **Notes belong to whoever wrote them.** They're in that person's download, and go with their account.

## Consequences

- Undo doesn't change who runs the game. Like who holds a seat, that's the room's to know and isn't in the game's log.
- Someone who stops being a co-Narrator during a game has seen everything. They wait like anyone without a seat, and the lead should
  think twice before giving them one.
- If the only Narrator goes for good, nobody can take over, and the game stays paused. A lead who may have to leave should choose a
  co-Narrator.
- In-person games keep one Narrator, because the game is on their device.
- Players know a handover happened, and to whom. The game's reveal doesn't list handovers yet.
- A role that lets someone run games only beside a co-Narrator, for people who are learning, can now be built.

## Alternatives considered

- **Everyone who runs the game being equal.** Two people going back at the same time would undo each other's work, and nobody would
  have the last word on closing the room.
- **Letting any player take over when the Narrator has gone.** They'd see every secret on their own say-so. Players voting for it
  would be safer, and can come with voting to pause (`AUT1`).
- **Letting a space's moderator take over from outside the room.** The design allows it. It waits until they
  can join a game that's being played without being a player.
