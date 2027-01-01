# 0155. What a Narrator sees of the games they've run

- Status: Accepted
- Date: 2026-12-30

## Context

[community.md section 6](../design/community.md#6-history-and-stats) gives Narrators stats of their own: the games they've run, with which setups and how many people, who came back, and how often each side wins,
which helps with balance. Section 8 adds what became of the games listed from each template.

## Decision

- **It's a page of its own, at `/you/games/ran`,** that only whoever ran the games sees, like [the dashboard of their games](0151-your-games-and-what-others-see.md) that links to it. It's added up in the browser from the
  same list, so the server sends and keeps nothing more for it.
- **How each setup came out** counts the games each side won and those nobody did. A setup in the directory is counted by itself, and all the others of a game together, since the server doesn't keep
  what they were. Games won on points aren't counted.
- **There's a percentage from five games on,** as on the dashboard. Before that it's only "2 of 3". Each number of times is said either way, because a Narrator knows how their own games came out.
- **Who came back** is whoever was in more than one, by the same rule as on the dashboard: only people who keep their games and whom the Narrator knows.
- **What people thanked them for running well** is said as the count they already see on their account page.
- **Nothing compares them with other Narrators,** and nobody else is told how their games come out.
- **Each template** says how full the games they listed from it got, what became of those seats, and how often each side won. A listing remembers the template it was filled in from, and so does each session of one
  that repeats. When the listing goes, its numbers are written down, without whose seats they were.
- **It's only their own games,** even from a template that's shared or published, and whoever made that isn't told how others get on with it. The numbers go with the template, and when they stop keeping their games.

## Consequences

- A Narrator who doesn't keep their games has an empty page, which says why.
- A side that has never won isn't listed, because a game's summary says only who won.
- Changing what a template says, by keeping another with its name, goes on counting with the same numbers.
- A listing that's taken down before it starts isn't counted.
- Few games with a setup say little about its balance, and percentages from five can still mislead. Each has the number of games beside it.

## Alternatives considered

- **Counting every Narrator's games with a setup together.** It would say more about balance, and also about small groups. A setup's page could show it once there are enough games.
- **Putting it all on the dashboard.** Most people never run a game, and the page is long already.
