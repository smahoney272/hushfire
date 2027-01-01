# 0087. Editing messages in a room's chat

- Status: Accepted
- Date: 2026-12-26

## Context

[Table section 3](../design/table.md#3-text-channels) wants messages to be editable for a short while, for example 30 seconds, and
marked as edited. In these games what someone said is evidence, so a change has to be plain to see. A few seconds is also too
little for someone who types slowly or uses a screen reader.

## Decision

- **Whoever wrote a message can change it for a minute** after it's sent, as often as they like. Nobody else can, not even the
  Narrator. The screen offers it only while it can be done, and the server decides.
- **Everyone who could read it is sent the new words, marked "edited".** Nobody in the room can see what it said before,
  the Narrator included.
- **It can be changed only while they could write it again to the same people.** Someone who's been muted or silenced, whose
  channel has closed, or whose channel's members have changed since, can't.
- **The new words are checked like any others,** and count towards how fast someone can write. Slow mode doesn't stop a change.
- **What it said before is kept,** as long as the message is. A report about it shows moderators each version, and it's in its
  writer's copy of their data. The database refuses new words that would lose the old ones.

## Consequences

- A message can be changed after someone has answered it. The mark says so, and a minute limits it.
- A report keeps the versions there were when it was made. The time to change a message can end while someone is still
  typing: they're told, and their words stay on the screen.
- A screen reader isn't told of each change, since a slip put right isn't worth interrupting for. The mark is read with the
  message.

## Alternatives considered

- **30 seconds,** as the design suggested. Opening the menu, changing the words and saving takes longer than that for many
  people using only a keyboard or a switch.
- **Showing everyone what it said before.** Then a slip that gives someone away could never be put right. Taking a message down
  hides it too.
- **Letting each channel or setup choose.** It can come with setups for channels (`TXT3e`), if anyone asks for it.
