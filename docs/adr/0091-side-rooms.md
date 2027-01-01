# 0091. Side rooms

- Status: Accepted
- Date: 2026-12-27

## Context

In many games players go off in twos and threes to talk, and the rest of the table sees who went with whom. The design is in
[table section 2](../design/table.md#2-rooms-whispers-and-private-wakes). Side rooms come first in writing. Voice will use the
same rooms ([ADR 0015](0015-one-routed-connection.md)), so who's where has to be settled in one place.

## Decision

- **Side rooms are a kind of channel** that a pack declares with `kind: side-rooms`. Who can be in one, and when, is in the
  words packs already use for channels. Setups and the Narrator turn them on and off as they do any channel
  ([ADR 0090](0090-turning-channels-off.md)). The usual channels have them, turned off.
- **The server keeps who's in which room, outside the game's log.** Undoing a step of the game shouldn't move people, and moving
  isn't part of what happened in the game. A server that restarts sends everyone back to the table.
- **Everyone sees which rooms there are and who's in them.** Only those inside see who's been asked in and who's knocking.
- **Each player is in one room at a time.** Whoever starts a room asks others in. The door is open, answers to a knock,
  or is closed, and whoever has been there longest can change it. Someone told "not now" can't knock at that room again.
- **Only those in a room can read what's said there, and the Narrator isn't one of them.** Players are told so. A
  message keeps who was there, like any other. What someone's been told in side rooms stays together in one channel on their
  screen, each message with who was there.
- **Someone who can't be in one any more is taken out** when everyone can see why: night falls, they die, or side rooms are
  turned off. Someone who's secretly been kept from writing stays in, because leaving would show it.
- **A block isn't shown.** Whoever is blocked can ask or knock, and sees only that nobody has answered. The player who blocked
  them isn't told. The safety rules decide who can talk to whom in private.
- **Reports work as anywhere else,** with the words around a message, because moderators may need what the Narrator can't read.

## Consequences

- [ADR 0064](0064-chat-in-rooms.md) said the Narrator reads everything. That holds everywhere but here.
- A blocked player who's in the same game can still walk through an open door.
- Folk Werewolf and Folk Mafia have side rooms for a Narrator to turn on. A game run by the rules needs a setup that does.

## Alternatives considered

- **Rooms as part of the game's state.** Replays would show them. Undo would move people about, and every knock would be an
  entry in a permanent log.
- **The Narrator reads side rooms unless a setup says not.** They read team channels to run the game. Nothing they do needs what
  two players promise each other, and people talk differently when someone's listening.
- **A channel on the screen for each room someone's been in.** After a long day that's a row of dead tabs to look through.
