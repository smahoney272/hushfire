# 0054. Changing the team in the console

- Status: Accepted
- Date: 2026-12-24

## Context

Only `hushfire-server team`, run as the owner of the tables, could change who's in an instance's team
([ADR 0046](0046-cases-statements-and-appeals.md)). So whoever took over the web server couldn't make
themself a moderator. But an operator had to get to the server to add one, and nobody could be made an
auditor, whom [safety.md section 8](../design/safety.md#8-the-audit-log) asks for to check the operator.

## Decision

- **Operators add and remove moderators and auditors in the console.**
- **Making, changing or removing an operator still takes the command.**
- **The database holds that line, not the server.** The server's login still can't write to
  `instance_team`. It calls a database function, `change_team`, which only knows those two roles, refuses
  any change to an operator, and only acts for an account that is one.
- **The function writes the audit entry itself,** so no change made through it goes unlogged.
- **A moderator is 18 or over,** in the console and by the command, because they read reports of abuse and
  child safety. `change_team` checks the account's age band.
- **An auditor only reads the audit log.** They can't see the desk, a report or the rest of the console,
  and don't count as someone else who could decide an appeal.
- **The log keeps a case from anyone who's part of it:** whoever reported it, whoever it's about, and
  whoever was in the room. They see that there's an entry, its number and when, and that it's kept from
  them. Leaving it out would leave a gap in the numbers that says the same, with no reason given.
- **The log doesn't show room ids,** because a room's id lets people into it. It shows an email address only
  for someone in the team now, and otherwise an account's id.

## Consequences

- **Someone who takes over the server could make a moderator,** who can read reports, by naming an
  operator's account. It would be in the audit log. Before, they'd have had to read the reports from the
  database, which the server can do anyway.
- An operator whose session is stolen can lose the instance's reports to a new moderator, but not the
  instance.
- The age is the one they gave, so the limit stops mistakes, not someone who lied. Trying it tells an operator
  that an account is for someone under 18.
- A moderator under 18 from before the limit stays until someone takes them out. Operators, who can read
  reports too, have no such limit, and auditors, who can't, don't need one.
- A case stays with a moderator who's taken out of the team until an operator takes it over.
- Whoever has the owner's login can still see and change everything, as before.

## Alternatives considered

- **Letting the console make operators too.** One stolen session could then lock out everyone who runs the
  instance.
- **Letting the server write to the table, and checking in its code.** A mistake there, or someone who took
  over the server, could make an operator.
- **Making auditors by command only.** An auditor is there to check the operator either way, and the entry
  that adds or removes one is in the log.
