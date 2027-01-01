# 0178. Going back to an earlier step

- Status: Accepted
- Date: 2026-12-31

## Context

[engine.md section 6](../design/engine.md#6-correcting-mistakes) says that a Narrator can go back to where a mistake happened, put it right, have everything after it played again, and be told what players heard that's no longer so. The engine could do that in one call. The boards only went back one step at a time and said nothing of what had been told. A correction couldn't have a reason, and the reveal didn't show that there had been any.

## Decision

- **Any step in the Narrator's story can be gone back to.** They choose it from a list, see everything they'd go back over, and go back to just before it. A step is one thing someone did, however many inputs the log holds for it.
- **Undoing a death or the end of the game takes a second press.** The authority refuses it without. **Go back a step** doesn't ask, as it's only ever the last thing done, which is on the screen.
- **Putting it right and playing the rest again are two steps,** and not one call as in the engine. The Narrator goes back, does the step again with the controls they always use, and presses a button to put back what came after. What doesn't fit any more is left out. Pressing it before doing anything else puts everything back, so going back can be undone too. It's offered until more than one step has been done.
- **What players were told that no longer stands is listed for the Narrator,** worded as each player saw it. It leaves out what still holds, and shrinks as the same things are said again. The app tells the players nothing by itself. Their own story shows only what stands now.
- **Only the Narrator who leads can go back,** as before. Another Narrator sees the list and has no buttons.
- **A correction can have a reason,** up to 200 characters. It's kept as other written words are, outside the log, for 30 days. Only Narrators read it, in their story.
- **The reveal lists what was put right, for everyone:** that the Narrator went back, each life, role or side they changed by hand, a chain of effects that was stopped, and roles that were drawn again because a draw broke the setup's rules. It doesn't say what was undone, or give reasons. The list isn't there if nothing was.

## Consequences

- Players learn at the end that something was corrected, though nobody told them at the time.
- A step put back is new in the log. Whatever is drawn in it is drawn afresh, so an answer or a tie can come out another way. The list then shows what that changed.
- In games the rules run, nobody can go back this way.

## Alternatives considered

- **Choosing the right input while going back,** as the engine's one call does. Every control on the board would need a second form that acts on the past.
- **Telling each player what changed.** At a table that would say who had been told something, and the Narrator may want to let it lie.
- **Showing the reasons in the reveal.** They're a Narrator's own words, which the reveal leaves out ([ADR 0079](0079-the-end-of-game-reveal.md)), and may name someone's mistake.
