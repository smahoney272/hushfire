# 0064. Chat in rooms

- Status: Accepted
- Date: 2026-12-25

## Context

[ADR 0063](0063-text-chat.md) says who can read and write in each channel at any moment. The server has to turn that into
who's sent each message, including someone who joins a channel later, or whose connection drops. A chat is also an easy
place to leak from: a number that skips, an answer that differs, or a "new message" on a channel that should look empty.

## Decision

- **Who can read a message is settled when it's sent,** and kept with it: the people in its channel then, or everyone in the
  room if the channel is open to all. Someone who joins a channel later sees only what's written from then on. Someone who
  leaves one keeps what they've read. It's kept as people and not seats, so a seat that changes hands takes no
  messages with it.
- **The Narrator reads everything** but side rooms ([ADR 0091](0091-side-rooms.md)) and whispers ([ADR 0093](0093-whispers.md)), and players are told so where they write.
- **Nothing says a hidden message exists.** Message ids are random. Writing in a channel someone isn't in, or asking for
  its messages, gets the same answer as a channel that isn't there.
- **The room has a channel of its own,** for the lobby and once a game is over. During a game people can read it but not
  write, so nobody talks past the game's rules. When a game ends its channels can be read and no longer written in, and
  what was private stays private.
- **A message can be taken down by whoever wrote it, or by the Narrator.** It then says only that it was removed, and by whom.
  The words stay for moderators. The server's login can't change what a message says.
- **The Narrator can mute someone.** They can still write to the Narrator, because someone who can't ask for help or say
  what's wrong is worse off than the table is. Only the two of them are told.
- **In rooms minors can join, messages are checked with the word list for names,** and one with a blocked word isn't sent.
- **The server says which links in a message work.** Only `https` ones can. In rooms minors can join they're plain text, unless
  they're to a site in the instance file's `[chat] links` or the safety settings allow them.
- **A person can send six messages at once, and then one every two seconds.** A message has up to 500 characters
  and 12 lines.
- **Messages are deleted after 30 days,** with the room, or with the account that wrote them. They're in the account's download.
- **A room that relays an in-person game has no chat.** Its players are together.

## Consequences

- Each message is a row and a write. The room's task holds none of them, so a long game costs no memory. A connection
  reads the last 50 in each channel when it opens, and asks for more.
- A player who's converted to a team doesn't see what its members said before. A pack can't change that yet.
- Rooms only for adults have no word filter yet. `TXT3` brings a setting that turns it on.

## Alternatives considered

- **Working out who can read each message whenever it's read.** One rule covers old and new messages, and a rule that changes
  shows someone what was written when they weren't there.
- **Numbering messages in order.** It makes catching up simple, and a gap tells players that something was said in private.
- **Keeping messages in the game's log.** Undoing a step would undo what people said, and the log has no free text
  ([ADR 0025](0025-free-text-in-prompts.md)).
