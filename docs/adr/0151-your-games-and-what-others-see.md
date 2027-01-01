# 0151. Your games are yours: a private dashboard, and a small profile for others

- Status: Accepted
- Date: 2026-12-30

## Context

[community.md section 6](../design/community.md#6-history-and-stats) gives a player a full, private dashboard of their games, and says what others see is deliberately small, so that nobody is asked for 200
hours before they're let into a game. The two are designed together here, because each is what the other leaves out.

Until now the server keeps nothing of a game once its room is deleted, but for [a league's points](0145-leagues.md) and [which setups someone played](0143-likes-and-plays.md).

## Decision

### What's kept

- **A summary of each online game, once its reveal has been shown,** as a league's points are. Before that, the sides are still secret. Going back takes it out again, and a game that's ended early or never
  revealed isn't kept.
- **The summary says** the game, which setup it was if that's in the directory, how many played, when it started, how long it lasted, which sides won, and whether a Narrator ran it. There's no
  free text and nobody's name in it.
- **Each seat has a line:** the role and side it ended with, whether it won, and the account that held it at the end, if that has chosen to keep its games. Its seat's number is kept too, for [the recap](0152-recaps.md).
- **Accounts keep their games unless they turn that off.** Turning it off deletes their links to every past game, and says so first. They can also take themself out of one game. Either way the line is left with nobody
  on it, as when an account is deleted. A summary with no accounts left on it is deleted.
- **Guests aren't linked to anything,** and neither is anyone in a game played in person, since the server never sees it.

### The dashboard

- **It's at `/you/games`, and only the account it's about can see it.** Not friends, a space's owner or the instance's team, and it isn't in a case about them. It has no link to share.
- **It opens with a sentence, not a wall of numbers:** how many games, how many evenings, and what they've been most. Everything below can be narrowed to one game or the last three months or year.
- **Then, in this order:** games by month; how often each side they were on won; the roles they've had, as the pack's own pictures with how many times; the games and setups; the people they've played with most; and
  the games they ran, if they've run any.
- **A win rate always comes with how many games it's from,** and there's none for fewer than five.
- **Nothing in it scores, ranks or congratulates.** There are no levels, streaks, badges or targets, which would turn playing with friends into keeping something up.
- **People they've played with** are only those who keep their games too, and never someone either has blocked. They're named as they are in a space both are in, or as friends are, and otherwise left out.
- **Every chart is a list first.** The number is always in words beside its bar, so that nothing needs colour or sight to read.

### What others see

- **A profile page says** someone's name, picture and pronouns, as wherever else they're shown; the games they've played, by name alone; their kudos, rounded as on a listing; and how they describe their own
  experience, if they've said.
- **It never says** how many games, how often they won, their hours, what they were, who they play with or when they last played. Someone can't choose to show those, or they'd be asked to.
- **They can hide the games they've played,** or any one of them, and what they were thanked for, which hides it on games they list too. A game that only one space has is never named, because it would
  say which space they're in.
- **They can show their reliability record** ([ADR 0127](0127-reliability-record.md)). It's off until they do, and leaves out how many games they came to.
- **A page has no address of its own.** It's opened from where two people know each other: as friends, in a space they share, or from a game they played in the last 30 days. It has the name they're
  known by there, and a photo only where that space shows photos. Whoever can't see it is told there's nothing there.
- **Who can open it is already a safety setting.** By default everyone signed in can see an adult's and only people in a space they share a minor's. A minor's games stay hidden unless the
  instance allows showing them (`minor_histories`).
- **Joining a game never asks for any of it.** Whoever runs a listed game is shown the reliability record and nothing from here.

## Consequences

- The server keeps more about people than it did, so the privacy template says so, and it's all in their download.
- Someone who plays only in person has an empty dashboard. The page says why.
- The Narrator's own stats and a space's come from the same summaries, as does each game's recap (`POL2`), so what's kept is settled once.
- A page says the same wherever it's opened from, so someone who knows a person by two names could work out that it's one person. The page where they choose what others see says so.
- A game's summary can outlast everyone's link to it only while somebody else in it keeps theirs.

## Alternatives considered

- **Keeping nothing unless asked.** It would be the most private. Most people would find an empty page on the day they first wondered, and what's kept is seen by nobody else.
- **Working it out from each game's log.** The log goes with the room, and reading thousands of them to draw a page is slow.
- **Letting people choose to show their numbers.** Then not showing them says something too.
- **Showing the instance's team a player's history.** A case has what was reported. How often someone was the werewolf isn't evidence.
