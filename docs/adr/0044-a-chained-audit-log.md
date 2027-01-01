# 0044. The audit log is chained, and old entries keep only their fingerprints

- Status: Accepted
- Date: 2026-12-23

## Context

[safety.md section 8](../design/safety.md#8-the-audit-log) asks for a log where tampering shows,
because each entry carries a fingerprint of the one before it. It also asks for entries to go after
two years, except those under a legal hold. Those pull against each other: deleting an entry breaks
a chain in the same way tampering does, and a hold leaves entries standing in the middle of what's
deleted.

The server's login can only add entries (migration 0013), so it needs some way to delete old ones
that someone who takes over the server can't use to hide what they did.

## Decision

- **Each entry has two fingerprints.** Its digest is of what it says, with a random salt. Its
  fingerprint is of the digest, its number, its time and the fingerprint before it. Each tenant has
  its own chain.
- **Clearing an old entry deletes what it said and its salt, and keeps the fingerprints.** The chain
  can still be checked from the first entry to the last. Without the salt, nobody can test a guess
  at what an entry said against its digest.
- **Postgres adds the chain,** in a trigger, one entry at a time. The server can't choose an entry's
  number, time or fingerprint.
- **The server clears by calling a database function** that runs as the tables' owner. It refuses to
  clear anything less than a year old, whoever asks, and leaves entries of a case under a legal
  hold.
- **The server works the chain out again for itself,** in Rust, from what the entries say. It
  doesn't ask the database's functions, which whoever changed an entry could have changed too.
- **A fingerprint is kept somewhere else.** The tables' owner could write a whole new chain, or drop
  its end, and it would hold together. The server logs the last fingerprint once a day, and
  `hushfire-server audit-check` prints it and checks the log against one kept earlier.

## Consequences

- Adding an entry waits for any other that's being added, until its transaction ends. The log
  records what moderators and operators do, which is rare enough.
- A cleared entry leaves about 100 bytes for good, with its number and time. That says something was
  logged then, and nothing about what or who.
- The check reads the whole log. That's fine for the size this log reaches. If one ever outgrows it,
  a check can start from a kept fingerprint.
- A column added to `audit_log` later isn't covered by the digest until a new version of the digest
  is. The trigger and the check have to change together, and a test fails if they disagree.

## Alternatives considered

- **Deleting old entries and starting the chain at the oldest left.** Simple, but removing the first
  entries would never show, and a legal hold would break the chain.
- **Keeping everything, and blanking names.** Entries hold ids and moderators' reasons, and a reason
  can say anything about someone. Data that's no longer needed should go.
- **The server working out the chain as it adds entries.** Less in SQL, but any other writer could
  leave it out, and a server that's been taken over could write whatever chain it liked.
- **An outside timestamping or ledger service.** Stronger proof, but every instance would depend on
  it. Keeping a daily fingerprint gets most of the way with none of that.
