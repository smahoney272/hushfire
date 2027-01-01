# 0021. Online rooms, joined by link

- Status: Accepted. Guests are now asked their age: see [ADR 0022](0022-guest-ages-and-room-audiences.md).
- Date: 2026-12-17

## Context

The first online table is text-only, joined by invite link, with no accounts (overview, milestone
1). The server is the authority ([ADR 0012](0012-game-authority.md)) and sends screens what
[ADR 0019](0019-screen-format.md) describes. Still open were how a device proves who it is, what is
stored and for how long, how a room survives a restart, and who may use this before the age screen
exists.

## Decision

- **Off until it's turned on.** `[rooms] online` in the instance file is `off` by default, and the
  server then has no room addresses at all. `invite_only` lets anyone open a room and anyone with
  its link join. Guests aren't asked their age yet, so it's for trying out, not for the public.
- **The link is the invitation.** A room's id is 128 random bits. Whoever opens the room is its
  Narrator.
- **Each device gets a key** when it joins, and whoever holds it is that person. The server keeps
  only its SHA-256. The key is sent in the first message on a connection and never in an address,
  because addresses end up in logs.
- **One task runs each open room,** using the same authority as the in-person board. Nobody is told
  of a step until it's in Postgres.
- **The log is stored one batch at a time,** with when each was accepted. When deadlines end follows
  from those times, so they survive a restart without being stored. The batch's number is the row's
  key, so if two servers ever run the same room, the second to write fails and reloads it.
- **Rooms nobody is connected to use no resources.** They're read back when someone returns. A
  deadline that ran out meanwhile gets another minute, so a server being down costs nobody a turn.
- **Who is connected isn't updated at night,** because a private wake could look like a disconnect.
  By day, someone is shown as gone after ten seconds.
- **A room is deleted whole,** names included, when its Narrator closes it, or some days after it was
  last used: 30 by default, set by `keep_days`.

## Consequences

- The rules, corrections and timers can't differ between an online game and one in person.
- Someone who loses their device's storage loses their seat. The Narrator can still answer for it.
- Until guests can be asked their age, an operator has to choose to turn rooms on.
- Names that look the same when typed differently, such as with full-width letters, count as the
  same name. Letters from different alphabets that look alike don't yet.
- One person can have a room open in four places. A fifth closes the oldest, and says so.
- Otherwise names are checked for length and invisible characters only. The word filter comes with the safety
  work, and so does text chat, which needs reports and retention. Until then, players talk
  somewhere else.
- Limiting how many rooms one address can open is left to the proxy in front of the server.

## Alternatives considered

- **Cookies for identity.** No key to handle in the app, but another site could then open a
  connection as the player, and one browser couldn't hold two seats for testing.
- **Keeping the whole game as one saved text.** Simpler, but it's rewritten at every step, and
  nothing would notice two servers running one room.
- **Storing when each deadline ends.** Quicker to read, but it could disagree with the log.
- **Leaving the rooms out until the age screen is decided.** Safe, but nothing could be tried.
