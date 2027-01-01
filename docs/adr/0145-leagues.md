# 0145. A league keeps score for those who join it, once a game is revealed

- Status: Accepted
- Date: 2026-12-30

## Context

[community.md section 8](../design/community.md#8-creator-tools) lets a space run leagues, with leaderboards that exist only inside them, and left how they score to be
decided. The owner agreed the scoring on 2026-12-30: a point for playing and two more for winning, a table for each season, and brackets later.

The end of a game says which side won, but not who was on it. That's hidden until the reveal ([ADR 0079](0079-the-end-of-game-reveal.md)), and until then the Narrator can go
back to before the end. Standings that moved when a game ended would tell anyone who looked which side each player was on.

## Decision

- **Whoever can change a space's settings runs its leagues,** up to five. Everyone in the space sees the standings, and nobody outside it does.
- **People choose to join.** Only those who have joined are named or counted, whoever else is in the game. Leaving deletes their results, and so does leaving the space.
- **Whoever opens a room in the space, or in one of its groups, chooses whether its games count,** and in which league. The lobby tells everyone before they play. It can't be
  changed once the room is open.
- **A game counts once its reveal has been shown.** Going back takes it out again. A game that's ended early, or never revealed, doesn't count.
- **A point for playing, and two more for winning.** A player wins if the side they ended on does, including a shared win. A drawn game has no winners. A game that keeps
  scores over rounds ([ADR 0122](0122-scores-over-several-rounds.md)) is won by whoever won the match.
- **Whoever holds a seat at the end is the one who played it.** Those who ran the game, stood by or left get nothing.
- **Players with as many points share a place.** There are no tiebreaks.
- **A new season starts when whoever runs the league says so,** with everyone on nothing. A game counts in the season that's being played when it's revealed. Twelve seasons are kept.

## Consequences

- The server keeps which rooms' games someone in a league played and whether they won. It's in their download, and goes when they leave the league.
- Someone who always runs the games stays at the bottom of the table.
- Playing more often gives more points, so the table rewards turning up as well as winning.
- A game played in person isn't seen by the server, so it can't count.
- Someone who joins a league after a game was revealed doesn't get it.
- The space's log says who started a league or a season, or deleted one.

## Alternatives considered

- **Counting a game when it ends.** It's sooner, and gives away sides before the reveal.
- **Points for each win divided by games played.** It's fairer to people who play less, and puts someone who won their only game at the top.
- **A rating that moves with who was beaten,** as in chess. It means little where sides are dealt at random, and nobody could work out why it moved.
- **Counting everyone in the space.** Nobody would have chosen to be ranked.
