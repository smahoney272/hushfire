# 0052. Handing a case over

- Status: Accepted
- Date: 2026-12-23

## Context

An operator may have to report a case to the police, the UK's NCA or NCMEC
([the runbook](../operators/child-safety.md)). Until now they had to read the account's email address from
the database. And a hold ([ADR 0046](0046-cases-statements-and-appeals.md)) kept the reports but not who
they were about: someone who deleted their account a week before the police asked was gone.

## Decision

- **A hold keeps a copy of the account's details:** its id, when it was made, the age given, its ways in,
  and where it was signed in. Postgres makes the copy when the hold begins, in a trigger, and deletes it
  when the hold ends. The server can only read it, so nobody who takes over the server can change it.
- **The copy is only of the person the case is about.** Whoever reported it, or was in the room, can
  still delete their account and be gone.
- **An operator downloads a case as one file,** with its reports, their evidence, what was done, and the
  account's details as they were when held and as they are now. The file never names the account of
  someone who reported it, though the evidence has what they were called in the room.
- **An operator records whom they reported it to,** when and the reference number. That holds the case, so
  nobody can forget to.
- **Hushfire sends nothing to anyone.** Each authority has its own form and its own questions, and
  deciding to report is a person's job.
- **Only operators do either.** Moderators see the case and that it's held, not that anyone outside was
  told, because fewer people knowing is safer. The person it's about isn't told.
- **Both are in the audit log,** the download with its reason, the record with its reference number.
- **Operators see closed cases that are held** on the moderation page. Before this, nothing listed them.
- **People are told before they delete their account** that details may be kept for the police. It's said
  to everyone in the same words, so it doesn't hint that there's a case.

## Consequences

- Deleting an account no longer always deletes its email address. It stays only while an operator holds a
  case about it, and a hold has a logged reason.
- A hold has to begin before the account goes, which is at least seven days after someone asks to delete
  it. The runbook has operators hold urgent cases the day they arrive.
- Signing out everywhere, which deleting an account does first, ends its sessions. So a hold that begins
  after that has no record of where it was signed in.
- For someone who wasn't signed in there's only what they were called, because nothing else is known.
- The record of a report goes when its case does. UK law wants the reference number for five years, so the
  runbook has operators keep that themselves.

## Alternatives considered

- **Stopping an account with a held case from being deleted.** It would tell the person that there's a case.
- **Keeping details of every reported account.** Most reports are about rudeness, and need none of it.
- **Copying the details when an urgent report is made.** Nobody has read the report yet, so anyone could
  have someone else's details kept by reporting them.
- **Sending reports to NCMEC or the NCA from the app.** Both have ways to do that for registered
  providers. It could come later, but a small instance reports rarely, and this works with any authority.
