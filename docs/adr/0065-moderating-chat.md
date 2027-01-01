# 0065. Reporting and moderating chat

- Status: Accepted
- Date: 2026-12-26

## Context

[ADR 0064](0064-chat-in-rooms.md) put chat in rooms, with a Narrator who can take a message down and mute someone at their
table. Reports and moderators ([ADR 0046](0046-cases-statements-and-appeals.md)) knew only of people. The Narrator may be
the one who's being reported, or may not be there at all, so moderators need the same powers, and enough of what was
said to judge it.

## Decision

- **A report of a message copies it with the 20 before it and 5 after in its channel,** leaving out any the reporter couldn't
  read. The server makes the copy, so nobody can make one up. It's kept with the report and not for 30 days.
- **A message can be reported after it's been taken down,** by its writer or the Narrator, and after its writer has left. The copy has its
  words, which only the case's moderators see. The reporter still needs to have been able to read it.
- **A message that can't be reported gets one answer,** whether it's their own, isn't there, or is one they can't read.
- **Moderators can take down a message that was reported,** and no other. Everyone sees that a moderator removed it, and only its
  writer is told why. Undoing that, or an appeal that succeeds, puts it back.
- **A moderator's mute stops someone writing in every channel, even to the Narrator.** It's for abuse, which the Narrator
  can be the target of. The Narrator's own mute is for order at one table, and leaves that line open.
- **A mute always ends,** after a number of days a moderator chooses. It counts where a ban by the same moderator would: every
  room on the instance, or a space's or a group's rooms. A guest is muted in the room they're in.
- **Only the person muted is told,** and why. The Narrator isn't, since it may have been for something in another place.

## Consequences

- Someone who's muted for good reason can still play: votes, choices and what a game asks them to type aren't chat. Someone who
  abuses those has to be removed from the game.
- A guest who's muted can come back with a new name. Locking the room is the answer to that, as it is for a ban.
- The Narrator may wonder why someone's gone quiet, and the person can say so aloud or by other means.
- The reporter can't tick other messages to send with a report yet. [safety.md](../design/safety.md#4-reports) describes it.

## Alternatives considered

- **Letting moderators read a room's chat.** They'd see more, and so would anyone who misused the role. The reporter's
  copy is enough to judge what was reported.
- **Letting moderators take down any message in the evidence.** Quicker with a run of them, but the others were copied for context and nobody has
  complained of them.
- **Telling the Narrator about a mute.** It'd save them asking, and would tell them about someone's record elsewhere.
