# 0047. Blocks are between accounts, and checked on the way into a room

- Status: Accepted
- Date: 2026-12-23

## Context

Blocks always work, whatever an operator's settings
([ADR 0028](0028-instances-own-safety-rules.md)). [community.md](../design/community.md) wants them
checked on every way into a game. For now those ways are opening a room, joining one by its link, and
a guest signing in to the place they have.

Until now someone signed in still joined as a guest, and was offered their account a moment later. The
room didn't know who they were, so there was nobody to check a block against.

## Decision

- **A block is between two accounts, and counts both ways.** A guest has nothing that lasts to block.
  Someone who tries is told so, and what they can do instead: report them, or ask the Narrator.
- **Someone signed in comes into a room as their account.** The form says so first. This replaces
  asking them afterwards ([ADR 0026](0026-accounts-and-sign-in.md)). The younger of the account's age
  and the one they give counts. The board of an in-person game is still nobody's account.
- **A block with anyone in the room keeps an account out,** connected or not. It doesn't matter who
  blocked whom, or whether the other person is the Narrator. Someone a moderator took out for good
  doesn't count.
- **A block moves nobody.** Blocking someone in the same room leaves both where they are, for that
  room's later games too. Moving either would show everyone that it happened, and could spoil a game.
  The person blocking is told this, and can leave or ask the Narrator.
- **Nobody is told they were blocked.** They hear "Sorry, you can't join this room", as someone does
  whose age doesn't fit the room. It's checked last, so a full or locked room says that instead.
- **The list on the account page** has the name each person had when they were blocked, and never says
  which account they are.

## Consequences

- Someone blocked can still come in signed out, under another name. Only a room that needed accounts
  could stop that. A Narrator can take them out and lock the room.
- Someone turned away can sometimes guess that a block is why, by joining signed out. A block that
  works can't hide that completely.
- Whoever blocked someone is turned away from a room that person is already in, and isn't told why
  either. Telling them would say where that person is.
- Blocking someone says whether they're here with an account.
- If a moderator's removal is undone, the person can come back to a room that someone who blocked them
  has joined since. Blocks are checked on joining, not on coming back.
- The app remembers which rooms turned a device away, so undoing a block doesn't let that device back
  into the same room. The next room works.
- Signed in, people have fewer guest places, so a moderator who plays is more often known to be in the
  game ([ADR 0046](0046-cases-statements-and-appeals.md)).
- Whispers, voice, messages and friend requests already ask the policy engine about blocks, and will
  use these.

## Alternatives considered

- **Taking the blocked person out of the room.** Everyone would see who left just after what.
- **Only stopping the person who was blocked.** They would then learn, from getting in or not, which
  of them did it, and could sit in a room the other person can't avoid.
- **Blocking a device or an address.** It's easily got round, and blocks other people who share it.
