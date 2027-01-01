# 0057. Bans and appeals in spaces

- Status: Accepted
- Date: 2026-12-24

## Context

[ADR 0056](0056-queues-for-spaces-and-groups.md) gave spaces and groups their own reports. Their moderators still
couldn't keep anyone out: someone taken out of a space came back with its link. And the instance's team heard
every appeal, though [safety.md section 5](../design/safety.md#5-moderation) wants the first one heard in the
space.

## Decision

- **A ban is from the place its moderator acts for,** for some days or for good. One from a space covers its
  groups. It isn't a ban from the instance, which only the instance's team can give.
- **It can be given in a case, or from the list of members with no report.** Whoever runs a small club is usually in
  the game themself, so they could never handle a report from it.
- **It works at once.** They can't see the place or join it, and they're out of its rooms, even during a game.
- **They stay a member underneath.** When the ban ends, or an appeal succeeds, everything is as it was, with any
  role they had. Meanwhile other members don't see them in the list, and aren't told why. Moderators see who is
  banned, and can end it early.
- **Nobody bans another moderator.** Someone who can has to take the role away first, which the log keeps.
- **They're told as for any action:** the rule, the reason, when it ends and how to appeal. The space's page says
  they're banned too.
- **An action keeps which place it was taken for,** even one that counts only in a room. That decides who can end
  it early and who hears an appeal.
- **The first appeal is heard by another moderator of that place,** who isn't part of the case. If there isn't one,
  or the person now moderates there themself, it's the instance's team's. So is one nobody has decided in 14 days,
  one nobody there could decide any more, and one whose place is deleted.
- **A ban from a space can be appealed once more,** to the instance's team, within six months of the first
  decision. Nothing lighter can, and nor can anything the team has decided already.
- **Whoever acted or decided before leaves it to someone else.** Only the instance's team can ever have nobody else,
  and then the statement says so.

## Consequences

- One moderator can ban someone with no report and no second opinion. The log, the statement and the appeal are
  what keep that honest.
- A space's moderators can end only what was done for the space, even in a case that has moved up since.
- Someone who leaves a space while banned from it is still banned. The list of bans then has no name for them,
  because a name belongs to a member.
- The file of an account's data lists every appeal, so its format is now 2.

## Alternatives considered

- **Taking them out as part of the ban.** Undoing it on appeal would have to put back their name, roles and groups,
  and someone else could have taken the name.
- **A second appeal against everything.** The instance's team would hear every quarrel over a warning.
- **Letting the same moderator decide if a space has no other.** The instance's team is there, and nearly always
  has someone else.
