# 0088. Reactions to messages in a room's chat

- Status: Accepted
- Date: 2026-12-26

## Context

[Table section 3](../design/table.md#3-text-channels) wants a small set of emoji reactions with accessible names. In a game where
who can speak is part of the rules, a reaction is a way of speaking: a dead player's thumbs-up could answer a question.

## Decision

- **Six reactions:** agree, disagree, funny, surprised, doubtful and love it. Each is stored by its name, and the screen chooses
  the emoji. The name is always there for a screen reader, and is written out where someone chooses one.
- **Someone can react only where they could write now, to the same people who could read the message.** So nobody who's dead,
  muted or silenced can signal with one, and nobody who's left a channel hears of what's in it. This is
  [ADR 0087](0087-editing-messages.md)'s rule for a change.
- **Everyone who could read the message sees each reaction, how many there are and who gave them.** In a channel where
  someone's messages don't have their name, neither do their reactions, except for the Narrator.
- **Reactions count towards how fast someone can write.** Slow mode doesn't hold them back.
- **They go with the message.** One that's taken down shows none, and they're deleted when it is. A report keeps the ones its
  reporter could see. Someone's own are in their copy of their data.
- **Nothing is read out when one is added.** They'd drown out the messages. They're read with the message.

## Consequences

- A reaction that isn't allowed is ignored without saying why. The screen doesn't offer it, so this happens only if something
  changes just as it's pressed, or if someone reacts very fast.
- Messages from an earlier game or a channel that's closed keep their reactions, which can't be added to.

## Alternatives considered

- **Any emoji.** Some are abusive in ways a word list can't catch, and their names vary between devices.
- **Counts without names.** Who agreed is the useful part at a table, where everyone would see who nodded.
