# 0124. A poll is a module of its own, and its pack writes the question

- Status: Accepted
- Date: 2026-12-29

## Context

Some games ask everyone something that isn't about a player: whether to go on, or which way to go
([game-coverage.md](../design/game-coverage.md), `FAM1`). A vote chooses a player, a trial ([ADR 0121](0121-trials.md)) judges one, and the
Narrator's secret poll in `choices` asks a yes or no that only the Narrator sees the result of. None can run without a Narrator and decide what the
plan does next.

## Decision

- **A module, `polls`, asks one question in a phase of its own.** The settings name the question and its answers, and the pack's text words them.
- **The answer given most wins, or one given by more than half of everyone asked.** A tie has no winner. The module doesn't break ties, because
  what a tie means is up to the game.
- **A plan's exits can tell a result apart.** They wait for an event by its name, so a poll with a `passes` answer ends in `poll-passed` or
  `poll-failed`. Without one it ends in `poll-decided` or `poll-undecided`, and abilities read which answer won.
- **Nobody learns who has answered, or what, until it's counted.** Then every answer is shown, or only the counts with `ballots: secret`.
- **It can ask everyone, the leader or the chosen team.**

## Consequences

- A plan with more than two ways on needs a poll for each choice between two, or an ability that acts on the answer.
- Each count is a line of its own in the story, so a poll with eight answers has at least nine.
- What abilities do to votes, such as making one count twice, doesn't apply to polls.

## Alternatives considered

- **More kinds in `choices`.** The Narrator starts its rounds and acts on them, and a game without a Narrator has nobody to.
- **Answers for `vote`.** Its nominations, executions and dead votes are about players.
- **Exits that read an event's data.** Every plan and its checks would change, for one module.
