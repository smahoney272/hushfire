# 0103. Setups are kept on a device, with an account or in a space

- Status: Accepted
- Date: 2026-12-28

## Context

A Narrator can change a pack's setup before a game ([ADR 0102](0102-setups-of-your-own.md)). They want to play it again without making it
again, and to share it with the others who run games in their space. [community.md section 8](../design/community.md#8-creator-tools) also
wants a directory of setups published for everyone, which comes later.

## Decision

- **What's kept** is a name, the game, its modifiers and what's changed of its setup. It never says which version of the pack.
- **It follows its pack.** When someone uses one, the engine on their device checks it against the version they'd play. If it can't be
  played any more, it's chosen all the same, and the builder says what's wrong. A modifier the pack no longer has is left off, and they're
  told. A game that isn't offered where they are can't be chosen.
- **On a device, for anyone.** It needs no account and works offline, so a Narrator at a table has theirs with them.
- **With an account, for whoever is signed in,** up to 50. They're in the account's download and go when it does. They aren't copied to
  the device, which someone else may use next.
- **Shared in a space, for whoever runs its games or its groups',** up to 100. Other members aren't shown them, because the lobby already
  tells everyone what's changed.
  - Only someone who can run the space's games shares one, and it has to be one that can be played there.
  - Its name goes through the same check as a space's.
  - Whoever shared it can replace it or take it out. A moderator of the space can take out anyone's, and the audit log says so.
  - It stays when whoever shared it leaves. Their name is shown only while they're in the space.
- **Keeping one with a name that's already used replaces it,** so there's nothing else to learn for changing one.

## Consequences

- There's nothing to update when a pack changes, and nothing goes missing. The cost is that someone finds out a setup needs fixing only
  when they use it.
- Someone who keeps setups in two places has two lists, shown together. Moving one is keeping it again.
- Names shared in a space are something people write that others read. Moderators can take them out, but there's no button to report one.

## Alternatives considered

- **Keeping the pack's fingerprint.** A setup would always play as it did, on an old version that moderators may have taken down.
- **Only with an account.** Most in-person games are run without one, and often with no connection.
- **Showing them to every member of a space.** Players would have a list they can't use, and one more place to read names.
