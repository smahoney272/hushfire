# 0139. Regulars are kept a seat in each session, and take it each time

- Status: Accepted
- Date: 2026-12-30

## Context

[community.md section 8](../design/community.md#8-creator-tools) wants a standing roster, which whoever runs a game can turn on.
Regulars keep their seats from week to week, each confirms each session, and seats nobody confirms go to the waitlist at a set time.
A game that repeats lists each session as an ordinary listing ([ADR 0138](0138-games-that-repeat.md)), and a listing can already keep a seat for someone for a while, as it does for whoever's next on its waitlist ([ADR 0116](0116-joining-a-listed-game.md)).

## Decision

- **Whoever runs a game that repeats can make anyone who has a seat in it a regular.** There can be as many as there are seats. A game has no regulars until they do.
- **Each new session keeps a seat for every regular, as if it had come free for them.** They're told in their news, and by email if they chose that. They take it or turn it down for that session alone.
- **Seats nobody has taken by two days before go to the waitlist,** and then to anyone. When a session starts in less than four days, it's half of the time there is. That's the same for every game.
- **Missing a session, or saying no to it, changes nothing.** They're still a regular, and it isn't on their record.
- **Either of them can end it:** the regular, or whoever runs the games. A seat they've taken stays theirs. A block ends it too, and stopping the series ends it for everyone.
- **Someone who couldn't be shown a session is kept no seat in it,** such as someone banned from its space. Whoever runs the games isn't told that, or why.
- **Only whoever runs the games sees who the regulars are.** Each regular sees that they are one. Others see fewer free seats, and not for whom.

## Consequences

- A game whose regulars fill it looks full until two days before, so others have to go on its waitlist to get in.
- A kept seat counts as one of the games someone can have at once, but someone can go over that by being kept one.
- Regulars are asked again a day before, like everyone with a seat, if the game asks that.
- If a game has fewer seats than it had, those who've been regulars longest are kept one.
- There's one name for each regular: the one they asked to be called when they became one.

## Alternatives considered

- **Giving regulars their seats, which they give up if they can't come.** It's less to do, and empty chairs are what people who run games most complain of.
- **Letting whoever runs the game choose when unconfirmed seats go.** One more thing to choose for each game. Two days leaves time to fill a seat, and nearly every session is listed at least a week ahead.
- **Asking people whether they want to be regulars.** Being kept a seat commits them to nothing, and they can stop it in one press.
