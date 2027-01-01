# 0154. A space's stats, and keeping a copy of a recap

- Status: Accepted
- Date: 2026-12-30

## Context

[community.md section 6](../design/community.md#6-history-and-stats) gives a space's moderators its games each week, active and new members, how often people don't come, and which games are popular. It
also lets Narrators export the recaps of games they ran. [ADR 0151](0151-your-games-and-what-others-see.md) promises that nobody but a player sees how much they play.

## Decision

- **Whoever moderates a space by a role in it sees its stats,** and nobody else, not even the instance's team. A group's games count for its space.
- **They're totals, and name nobody:** games in each of the last 12 weeks, the games and setups played most in them, how many members there are and how many joined in the last 30 days, how many of them were
  in a game there in those days, and what became of the seats in listed games.
- **A number that could point at someone is left out.** Fewer than five active members are "fewer than five", and how many came isn't said of fewer than five seats.
- **People who don't keep their games aren't counted as active,** and the page says so. They chose that there'd be no record of it.
- **How many came is counted when a listing goes,** from the records each person has ([ADR 0127](0127-reliability-record.md)), and kept for six months as they are. It's three numbers for each game,
  without whose they were, so nobody's own record has to say where they'd been.
- **A week is seven days back from now,** which is the same wherever a moderator lives.
- **Whoever ran a game can save its recap,** as text to read or as data. It has what their page has, with people named as that page names them, so it's made in the browser from what's already there.

## Consequences

- The counts are of online games whose reveal was shown, and listed games in person count only towards who came.
- Someone who joined and left within the 30 days isn't counted. The server doesn't keep who left.
- A moderator who looks every day in a small space could work out who was in a game from how a total changed. They're in the space and could have asked.
- A saved recap is out of the server's hands: taking yourself out of a game doesn't change it. The page tells whoever saves one to think about who they give it to.

## Alternatives considered

- **Listing the most active members.** It's what [ADR 0151](0151-your-games-and-what-others-see.md) rules out.
- **Keeping which space each game on someone's record was in.** It'd make the count simple and say more about people than anyone needs.
