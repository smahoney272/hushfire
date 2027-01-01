# 0014. The log refers to seats, and data is kept in tiers

- Status: Accepted
- Date: 2026-12-16
- Amended: 2026-12-17 (the report buffer in spaces for minors)

## Context

Game history is worth keeping, but people have the right to be forgotten, and free text and
minors' data need shorter limits. Details are in
[engine section 8](../design/engine.md#8-storage-and-retention).

## Decision

- **The log refers to seats, never to people.** A separate table links seats to accounts.
- **Erasing a person deletes their seat links and free text.** Replays show "former player".
- **Each kind of data has its own default retention,** which operators can change and spaces can
  shorten. Spaces for minors start with shorter limits.
- **Voice is never recorded.** The later opt-in report buffer is off in spaces minors can join.
  Only the instance operator can turn it on there, never a space, and the flagship keeps it off.

## Consequences

- Someone can be erased without rewriting a permanent log.
- Names, account IDs and free text must never be put in an event, which needs a test.
- Text attached to a report or a legal hold is kept separately and audit-logged.

## Alternatives considered

- **Account IDs in the log.** Simpler lookups, but erasing a person would mean editing history.
- **Delete whole games on request.** Simple, but one player could erase everyone's history.
