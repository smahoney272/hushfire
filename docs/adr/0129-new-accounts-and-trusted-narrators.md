# 0129. Smaller limits for people new to listed games, and Narrators a space trusts

- Status: Accepted
- Date: 2026-12-30

## Context

[community.md section 5](../design/community.md#5-trust-and-reputation) wants new accounts to start with limits, and spaces to mark the Narrators they trust.
[ADR 0113](0113-public-listings.md) makes an account wait a day before it lists a game, and [ADR 0116](0116-joining-a-listed-game.md) lets anyone have a seat in 10 games and take 20 in a day.
Both are the same for someone who came yesterday and someone who's run games for a year. The design asked for "no public listings until they've played a few games". On a new instance
nobody has played any, so nobody could ever list the first.

## Decision

- **New means having come to fewer than 3 listed games in the last six months,** which the reliability record already knows ([ADR 0127](0127-reliability-record.md)). Nothing else
  is counted or kept. Whoever ran a game in person has it on their record now too, if anyone came. Online they already did.
- **Someone new can have 2 games listed at once instead of 10, and a seat in 3 instead of 10.** That's enough to start, and too few to fill a directory or hold seats all over it. They're told what lifts it.
- **A space can say that it trusts someone to run its games.** It's a role, "Trusted Narrator", which lets them run games as a Narrator does. The space's owners and admins give it, and whoever has it loses it as they would any other. The space can call it something else, and its log has each change.
- **Nobody gives it to themself,** and it's given in a space and not in one of its groups, because it speaks for the space.
- **A listing says so:** "Night Owls trusts Nia to run its games". It says who trusts them, and never that this app or its operators do.
- **Someone trusted there isn't limited as someone new.** They still wait the first day, which is there to stop throwaway accounts.

## Consequences

- A new space's owner has 2 games listed at once until they've run 3, or until another admin there trusts them.
- Several accounts of one person can still trust each other in a space they made. The space's name is on the listing, and a report about it reaches the instance's moderators.
- Someone who stops playing for six months is new again.
- "Verified" isn't used: it sounds as if somebody checked who they are.

## Alternatives considered

- **Counting every game someone plays online.** It would mean keeping a history of play before `POL2` decides what's kept, and leave out games in person.
- **A mark beside a member instead of a role.** Roles are already given, taken, named, logged and shown.
- **Trusting owners from the start.** Anyone can make a space.
