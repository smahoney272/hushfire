# 0121. A trial is a module that follows a vote

- Status: Accepted
- Date: 2026-12-29

## Context

Some games don't put whoever the vote falls on to death at once. They're put on trial: they defend themselves, and then everyone else says
guilty, innocent or abstains ([game-coverage.md](../design/game-coverage.md), `FAM1`). If they're let go, the day's voting goes on. The `vote`
module can already choose someone and only say so, with `outcome: announce`.

## Decision

- **A module, `trial`, tries whoever the last vote chose.** It runs in a phase of its own, with an exit for each way it can end, so the plan says
  what follows. After an acquittal it can go back to the vote.
- **The defence comes first.** It ends when the accused says so, the Narrator ends it, or time runs out. The judgement has a time of its own.
- **More guilty than innocent convicts.** Abstaining, or saying nothing, counts for neither side.
- **Nobody is told who has judged, or how, until it's counted.** Then every verdict is shown, or only the totals with `ballots: secret`.
- **A conviction is an execution to abilities,** which can stop it or react to it as they do after a vote. With `outcome: announce` the plan and
  abilities decide what it means.
- **If the accused dies or leaves, the trial is dropped.**

## Consequences

- A pack can have trials with a few lines in its plan and no script.
- What abilities do to the `vote` module's ballots, such as making one count twice, doesn't apply to verdicts yet.
- The number of trials in a day has no limit but the plan's own clock.
- The table can talk during the defence. Quieting everyone but the accused is for the pack's channels.

## Alternatives considered

- **Another kind of vote inside `vote`.** That module is already the largest, and its rules for nominations, ties and leaders mean nothing here.
- **A general poll with any choices.** It would need a pack to say what each answer does. It may still come, for games whose vote isn't about a player.
- **Putting the defence in `vote`,** before ballots open. The first vote decides who is tried, so there have to be two.
