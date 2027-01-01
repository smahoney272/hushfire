# 0168. Moving a game between devices

- Status: Accepted
- Date: 2026-12-31

## Context

An in-person game runs on the Narrator's device. [ADR 0037](0037-in-person-relay-and-backup.md) lets it be restored from its backup when that device is lost, by typing in its link and its backup code. [The engine's design](../design/engine.md#2-who-runs-the-game) also wants a game to move while its device still works, such as from a phone with a low battery to a tablet, with only one device running it at a time.

## Decision

- **Moving is restoring, made easy.** While players' phones are in the game, its device shows a QR code and a link. The device that opens the link asks whether to carry on the game, and restores the last backup.
  - The link holds the room and the backup code, in the part of an address that browsers never send to a server. It leaves the address bar once the game has come.
  - It's covered while someone has the setting for streaming on, as whoever has it can see every role.
- **The device it leaves stops.** The server tells it at once if it's connected. If it was away, its key no longer works when it returns, so it asks the server whether its backup code would still restore the game. If so the game has moved, and if not the room has gone and the game is still its own.
- **A device that has stopped keeps the game as it was,** and can bring it back the same way, carry on from its own copy without the phones, or delete it.
- **Without a connection a game moves by a file.** The file has every secret in it, and the app says so. It leaves out the room's key and the backup code, so players' phones join again. Nothing can tell the first device that the file was opened, so the Narrator does.
- **Each move raises the number of the authority in the game's log,** so a log can't take steps from a device it has left.
- **An answer given on a phone while the Narrator's device is away waits on that phone,** and the player is told. It goes when the device is back, if it's still being asked for. Only the last one is kept, and only while the page is open.

## Consequences

- Two devices can run copies of a game if someone opens its file and doesn't stop the first, or chooses to carry on both. Neither can reach the other's log, and players' phones follow only one.
- Whatever was done after the last backup is lost in a move by link. The app says when the last step isn't backed up.
- Whoever has the link can take the game over, as with the backup code. The Narrator can take it back with the same code.

## Alternatives considered

- **Sending the game straight from one device to the other.** Browsers need a server to find each other, so it wouldn't help without a connection.
- **The game itself as QR codes.** A long game would need a great many of them.
- **Keeping every answer given while the device is away.** Later ones could be to prompts that the game never reaches.
