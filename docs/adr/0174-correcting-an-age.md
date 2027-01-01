# 0174. Correcting an age

- Status: Accepted
- Date: 2026-12-31

## Context

An account's month and year of birth is given once, when it's made. [safety.md section 2](../design/safety.md#2-ages-and-audiences) says that moving to a younger age group is immediate and that moving to an older one needs a moderator, and nothing did either. Someone who had claimed to be an adult had no way to say otherwise, and kept what adults have: a photo, a moderator's reports of abuse, spaces for adults.

## Decision

- **Younger counts at once,** with no moderator in the way. In the same transaction they lose what their age doesn't allow: their photo, being vetted, a moderator's place in the instance's team, roles in spaces that take an adult, spaces and groups that aren't for them, and friendships the instance's rules no longer allow.
- **Older waits for a moderator,** who's told both age groups, the name on the profile and when the account was made. They aren't told the month and year. Nobody can agree to their own. The person is told why, either way, and can ask again.
- **An adult correcting to another adult's date waits for nobody,** since nothing depends on it.
- **A game under way carries on.** Being taken out in the middle would show everyone why. The lobby asks again, as it does when an instance's rules change ([ADR 0022](0022-guest-ages-and-room-audiences.md)).
- **Someone too young for the instance has their account closed:** the server bans it for being underage, signs it out and deletes it after the usual seven days. Signing in doesn't cancel that, as it would for a deletion they had asked for. A ban can be appealed, so a slip of the keyboard can be undone, and the account isn't deleted while an appeal waits. The date they gave isn't kept.
- **An operator can't be under 18,** so one who'd become so is refused until someone else has taken them out of the team.
- **The screen says all this before anything is sent,** to everyone alike, and asks whether the month and year are right.

## Consequences

- A moderator decides on very little. The guide for operators can say what to ask for, but this isn't an age check, and one can replace it later without changing the rest.
- A space can lose its only owner this way. It's then one without an owner, which the operators already see to ([ADR 0058](0058-overseeing-spaces.md)).
- The audit log says that someone corrected their age, and not to what.
- Someone could be refused, and make another account with an older date. Nothing here stops that, as nothing stops it when an account is first made.

## Alternatives considered

- **A moderator for both ways.** It would leave a child among adults until somebody looked.
- **Deleting an underage account at once.** A mistyped year would cost someone their account with nothing to be done.
- **Taking someone out of a game for adults in the middle.** Safer for the length of a game, and it tells the table their age.
