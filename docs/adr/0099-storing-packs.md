# 0099. Packs are stored whole, by fingerprint

- Status: Accepted
- Date: 2026-12-27

## Context

The server and the app play only the packs built into them
([ADR 0043](0043-the-games-come-from-the-packs.md)). Operators and spaces can install others,
so packs need somewhere to live, a way to a browser, and
a way to a board that has lost its connection. [ADR 0011](0011-pack-versioning.md) pins each game to the exact pack it started
with, and keeps old versions while anything uses them.

A compiled pack is one canonical JSON document with its rules, setups and text in it, named by its fingerprint. A saved game
already holds the whole document, so it can always be opened.

## Decision

- **The database keeps each compiled pack once, as that document, under its fingerprint.** A row never changes. A new version of a
  pack is another row.
- **What's installed is a separate list:** for each pack an instance or space has, the fingerprint in use. Updating a pack, or going
  back, changes only that.
- **Only the server compiles.** A phone is given the compiled document, checks it against its fingerprint and reads it, which
  refuses anything that isn't in canonical form. It never compiles a pack that isn't built in.
- **The app fetches a pack from an address with its fingerprint in it.** The answer never changes, so browsers keep it for good. The
  app is told the fingerprints with the games it can offer.
- **A player's phone fetches only a pack's words:** its names and text, and how its table is laid out. That's all it draws with, and
  much less than the whole pack. The room says which version it plays.
- **An offline board needs its packs beforehand.** The app keeps the packs of the games it offers with the rest of what it keeps for
  use offline, within a limit on their size, and says which games aren't ready to play offline.
- **A catalog is built from the built-in packs and the installed ones.** It never changes once built. A change in what's
  installed builds another, and games being played keep what they have.
- **Built-in packs stay built in.** They need no database, and nobody can install a pack with one of their names.
- **A stored pack stays for as long as it's installed, and then as long as rooms are kept.** Games and replays hold their own copy of
  the rules, but a player's phone in one still fetches the pack to word it. An open room
  counts as a use of the version it plays ([ADR 0011](0011-pack-versioning.md)), and saved setups will when there are some.
- **A pack isn't secret.** Anyone who has its fingerprint can fetch it, as anyone at a table can read its roles. A pack taken down is
  gone from its address too.

## Consequences

- Most of a pack is its text, and the app downloads every language of it at once. Splitting them can come later, if packs grow.
- A pack is stored again in each saved game. That's what makes a game safe from everything above, and games are deleted within
  weeks.
- The app's own list of games, which is generated when it's built, becomes the start of a list the engine gives it.
- Art is kept with its pack ([ADR 0109](0109-pack-pictures.md)).

## Alternatives considered

- **Files on disk or in object storage.** Cheap for big files, but these are small, and an instance would have another thing to back
  up and keep in step with its database.
- **Keeping the source files, and compiling when needed.** A later version of the compiler could give the same files another
  fingerprint, and a game would no longer be what it was.
- **Sending the app only the parts it draws.** Less to download, but an in-person board runs the whole game on the device.
