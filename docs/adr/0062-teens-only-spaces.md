# 0062. Teens-only spaces

- Status: Accepted
- Date: 2026-12-24

## Context

[Safety.md section 7](../design/safety.md#teens-only-spaces) lets an instance offer spaces for people from 13 to 17, once
it has a safeguarding lead, a vetted moderator and a published response time. Until now every instance refused the
rating.

A place full of teenagers is what someone who means them harm would look for, and the likeliest way in is to be an adult
who helps run it. Owners, admins and moderators of any space have to be adults
([ADR 0055](0055-spaces-and-groups-in-the-database.md)), so a teens-only space always has some. Vetting its moderators and
nobody else would leave its owner and its other adults unchecked.

## Decision

- **An operator fills in the checklist at `/console/safeguarding`:** the lead, how many hours it takes to look at an urgent
  report (72 at most), and at least one operator or moderator of the instance recorded as vetted. The server refuses to
  offer teens only until it's all there. The lead and the time are on the Safety settings page as soon as they're saved.
- **While teens only is offered, nothing that would undo the checklist is allowed.** Clearing the lead, taking the last
  vetted moderator out of the team and so on are refused, until the operator stops offering it.
- **Vetting is a date an operator records about an adult's account.** The check is done elsewhere. No certificate, number
  or result is kept, only the day it was done. It's in the account's own data and goes when the account does. Only
  operators see who's vetted, and recording or removing it is in the audit log.
- **Every adult in a teens-only space has to be vetted, and have a role there that does something.** That's its owner,
  admins, moderators and Narrators, not only its moderators. An adult with neither is kept out: they see nothing of it,
  its groups or its rooms. A role with no permissions is a label and doesn't count.
- **A vetted adult can follow the invite link, and then waits** until an owner or admin gives them a role. Whoever manages
  members sees that they're waiting. Nobody else is told they're there.
- **It's checked each time, not only on joining.** Someone who turns 18, loses their role or no longer counts as vetted is
  kept out from then on. They're put out of its rooms at once, even during a game, as a ban does. In
  other rooms a change to the rules waits for the game to end.
- **An operator chooses which adults, with a safety setting, `teens_only_staff`.** The default is any vetted adult.
  Stricter is vetted members of the instance's own team. Looser is any adult an owner gives a role, which only an instance
  that waived the checklist can choose. A space can ask for a stricter one than its instance's.
- **Waiving the checklist is one decision, and dropping vetting is another.** An instance that waives it can offer teens
  only with nothing filled in, and still lets in only vetted adults unless the setting is changed too. Each is confirmed
  first, written to the audit log and shown on the Safety settings page.
- **Its reports are only for people who are vetted.** An instance's moderator who isn't doesn't see them listed, can't open
  them, and can't moderate the space. A report keeps that after the space is deleted. **If nobody in the team is vetted
  any more, the operators see them,** because a report about a child that nobody can read is worse.
- **A space is for teens only from the day it's made, or never.** Changing one would put adults or teenagers out of a place
  they'd joined. Its groups are the same as it is.
- **Private rooms can't be for teens only.** They have no owner to answer for them and nobody to deal with reports nearby.
- **The database answers whether an account may help run one,** in one function that every query uses, so no list or queue
  can have its own idea of it.
- **The instance file can't offer teens only,** because the checklist is in the database. It's turned on in the app.

## Consequences

- An operator can record themself as vetted. Someone who runs the server can do anything to it, so this is a record that
  can be checked, not a lock.
- Ages are declared, not proved, so an adult who says they're 15 can still get into a teens-only space. Vetting covers the
  adults who say they are. Reports, blocks and the name checks are what's left for the others.
- A teens-only space whose owner no longer counts as vetted is listed for operators with the spaces that have no owner, and
  they can give it another.
- If the last vetted moderator deletes their account, teens only stays on with its checklist undone. The console says so.
- Nothing reminds an operator that a check is old. The date is shown, and how long one lasts differs by country.
- The flagship keeps teens only off until it has a vetted team (overview decision 10).

## Alternatives considered

- **Vetting only the space's moderators,** as the design first said. Its owner chooses them, and Narrators talk to players
  more than moderators do.
- **Letting unvetted adults in to look.** There's no reason for them to be there that's worth the risk.
- **Keeping certificates, or their numbers.** They're sensitive, and nobody here could check one.
- **Closing teens-only spaces when the checklist comes undone.** It would take a place away from the teenagers in it
  because of something they had no part in.
