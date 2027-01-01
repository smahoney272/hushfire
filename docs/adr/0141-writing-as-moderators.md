# 0141. A space's moderators write to a member as one, and read it together

- Status: Accepted
- Date: 2026-12-30

## Context

[safety.md section 3](../design/safety.md#3-the-policy-engine) lets a moderator, acting as one, message anyone who hasn't blocked them.
[Its section 7](../design/safety.md#7-minors) says that this can reach a minor, marked as moderation and written to the audit log.
Direct messages are between two people, and nobody else reads them ([ADR 0135](0135-direct-messages.md)).
A moderator who warns someone from their own name draws the reply, and any anger, to themself. The other moderators don't know that it was said.

## Decision

- **There's one thread for each member of a space,** between them and everyone who moderates it. All the moderators can read it and write in it.
- **The member sees "the moderators of" the space,** and is never told which of them wrote. The other moderators see who did.
- **The moderators begin it.** The member can answer once they have. Someone who wants to raise something reports it.
- **Only the space's own moderators read it.** The instance's team doesn't, unless a message is reported.
- **What a member chose doesn't stop it.** Neither who can write to them nor the settings for direct messages apply, and nor does age. A block stops the moderator they blocked, and not the others.
- **Each message a moderator sends goes in the space's audit log:** who wrote and to whom, and not what.
- **The rest is as for direct messages:** 500 characters, 20 a minute, 30 days, no writing from a game that isn't over, and none by someone whose chat is muted.
- **Blocked words are refused for everyone,** and links are plain text.
- **A member can report one.** It goes to the instance's team with what's round it and who wrote it.
- **Moderators don't write to each other like this,** since whoever got it would read it as one of the team.
- **Someone who leaves or is banned can still read the thread,** and neither side can add to it.

## Consequences

- A member can't name who wrote when they report it. The instance's team can see.
- One moderator reading an answer marks it as read for them all.
- An adult can write to a minor as a moderator. It's in the log, and every other moderator can read it. In a space with a single moderator, nobody else does unless it's reported.
- A moderator who deletes their account takes what they wrote with it. The log still says that they wrote.
- Groups with moderators of their own don't have threads. The space's moderators write for them.

## Alternatives considered

- **Naming the moderator to the member.** It's more open, and makes one volunteer the target of whoever is angry. A report still reaches the right person.
- **Letting members begin a thread.** It's a help desk, which small teams may not be able to keep up with. Reports have a queue made for it.
- **Letting the instance's team read all of them.** Nobody would know that they do. A report says why something is read.
- **Keeping the words in the audit log.** It never forgets, and messages do after 30 days.
