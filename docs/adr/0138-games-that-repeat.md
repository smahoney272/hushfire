# 0138. A game that repeats lists one session at a time, by its host's clock

- Status: Accepted
- Date: 2026-12-30

## Context

[community.md section 8](../design/community.md#8-creator-tools) wants weekly or custom schedules, such as every second Friday at 8pm, with each session listed automatically.
One session can be called off or moved without breaking the rest.
A listing already has its own seats, waitlist, room and reports ([ADR 0113](0113-public-listings.md), [ADR 0116](0116-joining-a-listed-game.md)), and an account can have only so many waiting.

## Decision

- **Whoever lists a game can say that it repeats: every one, two, three or four weeks.** Each session is an ordinary listing, which also says how often it's played.
- **The next session is listed when the last one's time comes, or once it's called off.** So there's normally one at a time, and it counts towards how many someone can have listed.
- **It keeps to the clock where its host is.** A game at eight is at eight all year, though the clocks change.
- **Moving a session, or changing what it says, is for that one alone** unless its host says it's for every one after it too. Then the rest follow from its new time.
- **Nothing is listed that its host couldn't list then.** Their roles, the space's rules, the game and the words are checked again each time. If something stops it, its host sees why beside their games, it's tried again each hour, and the series ends after 30 days of that.
- **A moderator can stop it.** Hiding a session holds the rest back until that's undone. A space's moderator who takes one down ends the series, and so does a space that stops listing games.
- **Stopping a series leaves the session that's listed.** Only its host sees their series.

## Consequences

- People can't take a seat more than one session ahead. Regulars are kept one in each session ([ADR 0139](0139-standing-rosters.md)).
- With a game every week, the next is listed a week ahead, and with one every four weeks, four weeks ahead.
- After the server has been off, sessions whose time passed are skipped.
- A host who doesn't look at their games may not notice that one couldn't be listed. It isn't in their news.
- "The first Friday of the month" can't be said.

## Alternatives considered

- **Listing several sessions ahead.** People could plan further, and one series would fill the directory and use up its host's listings.
- **One listing that moves to its next date.** Its seats, reports, record and room would each need a session of their own inside it.
- **Keeping the time in UTC.** It's simpler, and half the year the game would be an hour out.
- **A calendar rule (RRULE).** It says almost any schedule, which few games need, and is harder to choose and to read out.
