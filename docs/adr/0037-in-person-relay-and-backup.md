# 0037. In-person games reach phones through a room, and back up encrypted

- Status: Accepted
- Date: 2026-12-20

## Context

In person, the Narrator's device is the authority and works offline
([ADR 0012](0012-game-authority.md)). When there's a connection, the server should relay each
player's screen to their phone, take their answers back, and keep a backup of the game, so a lost
device doesn't lose it ([engine section 2](../design/engine.md#2-who-runs-the-game), build item
`M1-1`). Still open were how phones find the game, what the server holds and can read, how a phone
catches up while the board is away, and how a game is restored on another device.

Backups are encrypted on the board, with a key only the board shows, so the server stores bytes it
can't read.

## Decision

- **An in-person game opens a room for phones.** When the Narrator chooses to let players use
  their phones, the board opens a room as an online game does, marked as relayed. Players join by
  its invite link or QR code, through the same age screen and audience checks
  ([ADR 0022](0022-guest-ages-and-room-audiences.md)), and wait. The Narrator gives each one a
  seat on the board, and the room keeps who holds it ([ADR 0035](0035-room-seats.md)). Rooms have
  to be turned on for the instance, as for online games.
- **The board builds every screen.** It keeps a feed for each seat and for the public view, like a
  room's, and sends the server each update after every step. The Narrator's truth is never sent.
  The server passes a seat's updates only to whoever holds that seat, and the public view to
  anyone waiting.
- **The server keeps a copy of each feed while the room is open,** and catches a phone up from it
  as the board would, so a phone that reconnects while the board is away still has its screen.
  Copies are in memory only. If the server loses one, or an update doesn't follow on, it asks the
  board for the whole story again.
- **Answers go back to the board.** A phone's answer is passed to the board, which takes it for
  that seat alone, as a room does, and the reply comes back the same way. While the board is
  away, the server answers at once that the Narrator isn't connected, and phones say "Ask the
  Narrator". The Narrator can still answer for any seat on the board.
- **Backups are encrypted on the board.** Opening the room makes a backup code: 128 random bits,
  shown to the Narrator in groups to write down or photograph, and kept on the device. Two keys
  come from it: one encrypts the saved game with AES-GCM in the browser's own WebCrypto, and the
  other proves the right to restore. The server keeps only the SHA-256 of the second. After each
  step, while connected, the board uploads the encrypted game, which replaces the last one.
- **Restoring takes the room's link and the backup code.** The server checks the proof, returns
  the encrypted game and a new key for the Narrator, and ends the old device's key, so only one
  board relays at a time. The new device decrypts and carries on.
- **It's deleted with the room,** backup included, when the Narrator closes it or after the
  instance's `keep_days` ([ADR 0021](0021-online-rooms.md)).

## Consequences

- One engine still serves both ways of playing, and a seat sees exactly what it would in an
  online room.
- The server never holds an in-person game's roles or secrets in a form it can read. It does hold
  what it relays to each phone while the room is open, in memory, as an online room does.
- A lost backup code can't be recovered. The game is still on the board's own device.
- Steps taken while the board was offline reach the backup when it reconnects, so they're lost if
  the device is lost first ([ADR 0012](0012-game-authority.md)).
- A replaced board can't relay or back up any more, but it can still run the game offline. The
  game's log doesn't record the handover yet: authority numbers in the log were to come with moving games between devices, which [ADR 0168](0168-moving-a-game.md) does.
- The board's connection carries whole stories, so it's allowed longer messages than a player's.

## Alternatives considered

- **Readable backups, like online rooms.** Simpler, and the server could rebuild screens itself,
  but anyone running the server could read every in-person game, and restoring would still need a
  code.
- **The server runs a second copy of the game.** It could answer phones while the board is away,
  but it would hold the truth, and two authorities could disagree.
- **Phones talk to the board directly over the local network.** No server needed, but browsers
  can't open local connections without a server's help, and it would leave out the backup.
