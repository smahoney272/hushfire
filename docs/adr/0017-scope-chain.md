# 0017. Permissions follow a chain of scopes

- Status: Accepted
- Date: 2026-12-16

## Context

One instance hosts many communities, each with smaller groups inside it. Settings, roles and bans
all need a clear reach. Details are in
[community section 2](../design/community.md#2-spaces-groups-and-roles).

## Decision

- **Scopes form a chain: instance, then space, then group.** Every game lives in a space or a
  group, and every account has a personal space.
- **Settings inherit down the chain.** A lower scope can change only what the scope above allows.
- **Roles are granted at a scope** and reach everything below it.
- **Every moderation action states its scope.**

## Consequences

- One permission check serves settings, roles and moderation.
- Every record that belongs to a community carries its scope as well as its tenant ID.
- Spaces and groups arrive in milestone 2. Milestone 1 records only need to leave room for them.

## Alternatives considered

- **Permissions per space only.** Simpler, but groups would need a second system later.
- **Free-form nesting.** More flexible, but hard for people to understand and to test.
