# 0011. Pack versions and pinned games

- Status: Accepted
- Date: 2026-12-16

## Context

Packs change while games using them are in progress, saved or being replayed. Details are in
[game-model section 10](../design/game-model.md#10-versioning).

## Decision

- **A game is pinned** to the exact compiled pack it started with, by fingerprint.
- **Packs use semantic versions, checked by the compiler,** which refuses a release that
  understates its changes: patch for wording and art, minor for additions, major when existing
  roles play differently or are removed.
- **Setups follow patch and minor releases automatically.** A major release needs the Narrator's
  choice.
- **An open room does the same.** It keeps the version it was opened with until whoever runs its games chooses a major one, and
  only they are told of it. Games that come with the app always play as the app has them.
- **Old versions are kept** while any game, replay or setup uses them, unless the operator takes
  the pack down.

## Consequences

- An update never changes a game in progress.
- The compiler needs to compare two versions of a pack and tell what plays differently.
- Storage grows with the number of versions in use.

## Alternatives considered

- **Always use the latest version.** Nothing to store, but games could change under the players.
- **Trust authors to number releases.** Less work, but mistakes would reach every setup.
