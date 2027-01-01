# 0097. Players' notes stay on their device

- Status: Accepted
- Date: 2026-12-27

## Context

[table.md section 6](../design/table.md#6-aids-for-narrators-and-players) gives players private notes, marks on seats and a claims
tracker, private even from the Narrator. A note says what someone suspects, and can say what they know. If the server kept notes, they
would be in backups, reachable by whoever runs the instance, and one more thing that could reach another player by mistake.

## Decision

- **Notes and marks are kept in the browser and never sent.** The server has no request for them.
- **They belong to one game of one room.** The server tells everyone which of the room's games they're in, by its number, so a phone
  that slept through the lobby doesn't show the last game's marks in the next one. They're deleted when the next game starts, or when
  the player leaves the room. A device keeps at most ten rooms' notes.
- **A mark is a role or a team, suspected or certain,** and is always said in words with the seat's status, on this device only.
- **The claims tracker is worked out from the chat the device was sent** ([ADR 0089](0089-claiming-a-role.md)), and is kept nowhere. It
  says where each claim was made. A claim that's taken down leaves it, and one in a channel without names is in nobody's list.

## Consequences

- Notes don't follow a player to another device, and clearing the browser's data deletes them.
- They aren't in the copy of someone's data, since the server has none.
- Someone who can use the player's unlocked device can read them.
- The claims tracker lacks claims in older messages that haven't been loaded yet.
- Adding notes to the reveal, when a player chooses to, will send them then, through the same checks as any other shared text.

## Alternatives considered

- **Keeping them on the server,** encrypted or not. They'd follow the player between devices, at the cost of the server holding every
  player's suspicions.
- **Keeping them for the length of the visit.** Phones often drop a page from memory in the middle of a game.
