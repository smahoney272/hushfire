# 0128. Thanking people after a game

- Status: Accepted
- Date: 2026-12-29

## Context

[community.md section 5](../design/community.md#5-trust-and-reputation) wants kudos: positive tags that people who played together can give
each other, shown as counts. They help someone choose whose game to go to. Anything shown as a count can be collected, traded or used to
work out who someone is, and what's said after a game about hidden roles must not say anything during it.

## Decision

- **There are four things to thank someone for:** making people welcome, explaining things well, being a good sport, and running the game well, which is only
  for whoever ran it. There's nothing negative and no free text, so there's nothing to moderate.
- **Only once the game is over,** and only between people who took part in it: those with a seat and whoever ran it, in an online room. Both need an account.
- **A count is of people, not of games.** Each person counts once for each thing however often they play together, so two friends can't run it up.
- **Nobody's told who thanked them,** or when it happens. Their profile page says how many people did for each thing.
- **Others see it only on a game they could join:** what whoever listed it was thanked for, rounded down to 3, 5, 10, 20, 50, 100, 200 or 500 and up, and nothing below 3. An exact count would
  help someone recognise a person who goes by another name in another space.
- **A block ends it.** Whichever of two people blocks the other, what they thanked each other for goes, and nothing new is kept. Whoever sent it isn't told, as that would tell them about the block.
- **It's kept while both have their accounts.** The account's download has the counts both ways, and not who.

## Consequences

- The database holds who thanked whom, or it couldn't count each person once or undo it after a block.
- With few accounts at a table, someone can guess who thanked them. The form says so.
- Several accounts belonging to one person still count as several. Someone has to play a whole game with each of them.
- Someone can't take their thanks back except with a block, but they can keep the counts from others ([ADR 0151](0151-your-games-and-what-others-see.md)).
- Games in person can't be thanked for: the server doesn't know who was there.

## Alternatives considered

- **Counting each time.** The number would grow with how much someone plays with their friends.
- **Saying who thanked someone.** People would thank each other to be thanked back, and leaving someone out would be noticed.
- **Free text.** It would need moderating and could carry an insult.
- **Letting people thank each other from a list of past games.** It needs a history of who played together, which comes with recaps.
