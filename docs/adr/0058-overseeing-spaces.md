# 0058. Overseeing spaces

- Status: Accepted
- Date: 2026-12-24

## Context

[Safety.md section 8](../design/safety.md#8-the-audit-log) has space and group admins reading their own part of the
audit log, so the people who moderate for them are accountable too. And
[ADR 0055](0055-spaces-and-groups-in-the-database.md) lets an operator give an owner to a space that has lost its
own, but nothing told them which spaces those were, or who was in them.

## Decision

- **A place's owners and admins read its part of the log.** A space's has its groups', including those since
  deleted. Moderators don't read it.
- **What's in a room counts** if whoever did it was acting for the place, or was the Narrator. What the instance's
  team does in a space's room stays theirs, because it can be about a report the space isn't told of.
- **People are who they are in the space.** Entries never show an account's id or email address, or a room's id.
  Someone who has left, or was never in it, is only "someone who isn't in it", with the role they acted in. An
  entry about a group says which.
- **An admin isn't shown an entry about a case they're part of,** by the same rule as the console, **or who did
  something to them** before they were an admin. They see only that there's an entry, and when.
- **An admin's reading isn't logged.** The instance's team reads a space's entries in the whole log, which logs it.
- **The console lists the spaces with no owner:** those where every owner has deleted their account or is banned.
  The dashboard counts them.
- **An operator chooses one of its members,** 18 or over and not banned, and the log says so. This is the only time
  an operator sees who is in a space they aren't in. If nobody in it could be the owner, they can delete it.

## Consequences

- What a Narrator did in a space's room leaves the space's part of the log when the room goes. The whole log keeps
  it.
- An owner who's banned for a few days puts their space on the list. The list says why, and the operator can leave
  it. If they give it another owner, both are owners when the ban ends.
- The new owner isn't asked or told, except by their role on the space's page. Notices to an account can carry it
  once they carry more than moderation.
- A deleted group's log entry now also has its space's id. Groups deleted before this don't show in their space's
  log. Nothing has been released, so no real instance has any.

## Alternatives considered

- **Letting an operator read a space's log from its page.** That would be a second way round the rule that their
  reading is logged.
- **Making the longest-serving admin the owner automatically.** They might not want it, and an owner can be only
  briefly banned. A person can judge that.
- **Copying each entry's space into a column.** The log's fingerprints cover what an entry says, so a new column
  would need a second format for the chain. The queries are quick without it.
