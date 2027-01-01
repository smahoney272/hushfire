# 0077. Changing tonight's order

- Status: Accepted
- Date: 2026-12-26

## Context

The night order is the Narrator's checklist, and the design says that they can reorder or skip its steps. But a night's shape comes only from public facts
([ADR 0013](0013-release-points.md)), so that nobody learns anything from it. A Narrator who knows everything could break that without meaning to.

## Decision

- **The Narrator can move or skip any step still to come, for that night only.** The open step and those that are over stay as they are.
- **Everyone is told what changed.** Each step that opens already names its role to everyone, so a change can't be hidden. Saying so openly is
  fairer than leaving players to notice, and someone whose turn is skipped knows not to wait for it.
- **The screen warns the Narrator** that skipping a role because nobody has it tells the table so. It isn't refused: they may have a good reason, as at a real table.
- **Only the Narrator can.** A host doesn't know enough to, and in a game the rules run the order is the pack's.

## Consequences

- Moving a step can change what happens: a seer who acts before the wolves gets the answer from before. That's the Narrator's call.
- A skipped step can be brought back only by undoing.
- A change to every night belongs in a setup.

## Alternatives considered

- **Telling only the Narrator.** The table would see the order change anyway, without an explanation.
- **Skipping only the results.** The step would open and nothing would happen, which looks like a bug to whoever acts in it.
