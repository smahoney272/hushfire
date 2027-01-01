# 0056. Queues for spaces and groups

- Status: Accepted
- Date: 2026-12-24

## Context

[ADR 0046](0046-cases-statements-and-appeals.md) put every case with the instance's team.
[safety.md section 5](../design/safety.md#5-moderation) wants reports from a space's rooms to go to its own
moderators, who know the people. That raises risks the instance's team doesn't have. A space can be one person,
who's in every game. Its moderators can be friends of whoever is reported, or be the ones reported. They can
lose interest. And they aren't chosen by the instance.

## Decision

- **A case starts in the nearest place where someone could handle it:** the group, then the space, then the
  instance. Someone could if they moderate there, aren't banned, and aren't part of the case. So a report from a
  room the only moderator was in goes up at once.
- **A report about anyone who moderates a place skips that place.** Its moderators don't judge each other.
- **Urgent reports always go to the instance's team,** and take along the case they join, even if someone in the
  space had claimed it.
- **A case only moves up.** Whoever claimed it can pass it up with a note. One nobody claims within 72 hours
  goes to the instance, and so do a deleted space's. A deleted group's go to its space. The server looks every
  hour. It also frees a case whose moderator lost their role.
- **Moderators of a space see its groups' cases.** Moderators of a group see only the group's. Nobody in a space
  sees a case once it's gone above them.
- **The instance's team can see every place's cases,** apart from their own, and take one over. It's the
  instance's from then on.
- **Someone who's both acts for the place** in its cases. An operator who runs a club deals with it as its admin,
  and passes a case up to act for the instance.
- **What a place's moderators do counts only there.** They can make a note, warn, take someone out of a room and
  lock the room. Banning an account and taking a name away count everywhere, so they're the instance's. The
  statement says where an action counts.
- **They see only their place's part of someone's history,** with nothing about cases the instance has. They
  aren't told that a case is held or was reported to the police.
- **The audit log has each entry where whoever did it acted,** so a space's log won't show what the instance did.
- **Where a report happened is kept with it,** apart from whose queue it's in, and outlasts the place.
- **Asking for a name to be allowed goes to the instance,** because a name is allowed everywhere at once.

## Consequences

- An admin or an owner can take over a case from one of their moderators, as an operator can from one of theirs.
- A space's moderators see who reported something, as the instance's team does, and may know both people. The
  report form says so before anyone sends it. They have to be 18 or over
  ([ADR 0055](0055-spaces-and-groups-in-the-database.md)).
- Bans from a space, and appeals heard there, are in [ADR 0057](0057-bans-and-appeals-in-spaces.md).
- A case can wait up to an hour longer than 72 hours.

## Alternatives considered

- **Always the instance.** It's the safest, but a small team would have to judge every club's quarrels.
- **Always the space, with 72 hours to act.** A report about a space's owner would sit in front of them.
- **Copying a case to both queues.** Two teams could act on one thing, and tell the person different things.
