# 0116. A seat in a listed game belongs to an account

- Status: Accepted
- Date: 2026-12-29

## Context

A listing ([ADR 0113](0113-public-listings.md)) brings strangers to a game days before it has a room. [community.md section 4](../design/community.md#4-joining-a-game)
says how people get a seat. Until now a room in a space let in only that space's members, and whoever had a private room's link was let in to it. Neither
suits someone from outside who was given a seat.

## Decision

- **A seat is an account's, and is kept with the listing.** It's one of three things: asked for, had, or waited for. It goes with the listing or the account.
- **Taking one asks what they want to be called there,** which is checked as a name in the space is. It's all that whoever runs the game is told about them, besides a
  note if they write one. They aren't made a member of the space.
- **Every step checks the rules again:** asking, being accepted, moving up the waitlist and coming into the room. Each asks whether they'd be shown the listing now, so
  age, bans and blocks have one answer. If the answer is no, they're told there's no such listing, and nobody's told why.
- **Only whoever runs the game sees who has asked, who's coming and what they wrote.** Someone with a seat, or waiting for one, sees only their own. Everyone who's shown the listing sees
  how many seats are free and how many people are waiting.
- **Blocks are between the player and whoever runs the game** until people meet in the room, where they keep people apart as in any other. Telling someone that a seat isn't
  for them because of another player would say that the other player is coming.
- **A note is up to 300 characters** and passes the name filter. It's kept while they have the seat, because it may say what they need at the table, and goes when they're refused, they
  leave or the listing does. It's in their download until then.
- **A game can let people in its space have a free seat at once, and have everyone else ask.** Each person who's shown it is told which it is for them, and
  a search for games that let you in at once goes by the same.
- **Whoever runs it can invite people,** who then have a free seat at once however everyone else gets one. A game can be for those invited alone, and nobody else is
  shown it.
  - **By name,** from the people in its space, up to 50. Someone who turns it down isn't asked again. Whoever runs the game is never told that a game isn't for someone they
    invited, because that would say something about their age or a block.
  - **By a link,** which works for any account the game could be for until it's replaced or stopped. It's a secret that whoever runs the game can look at again, as a space's
    link is. Whoever followed it isn't on the list of who's coming until they take a seat.
- **It can ask up to three questions** of up to 100 characters, which everyone who's shown the listing sees and which pass the name filter. Nobody has to answer. Answers are up
  to 200 characters each and are treated as the note is. One is kept with its question as they saw it, and isn't passed on if the question has changed since.
- **Whoever runs it can report what someone wrote** when they took a seat, asked or waited. The report is about that person, keeps what they asked to be called, their note and
  their answers, and goes where a report of the listing would. Reporting them doesn't refuse them, and they aren't told.
- **Someone who's refused can't ask for that game again,** and is told only that there isn't a seat for them. Whoever runs a game can take a seat back in the same way.
- **Blocking someone lets go any seat either has in the other's games** at once. A seat of someone who's banned since goes the next time its game is full or whoever runs it looks.
- **An account can ask for 20 seats a day,** and have one, wait or have asked in 10 games to come.
- **A seat that comes free is offered to whoever has waited longest,** and kept for them for a quarter of the time until the game starts: at least 10 minutes, at
  most a day, and never past the start. If they turn it down or don't take it in time, it's offered to the next person. Someone who missed an offer is told so, and can
  wait again behind everyone else.
- **A seat that's kept for someone, or that someone's in line for, isn't free** for anyone else. Someone waiting sees how many are ahead of them, and nothing about who.
- **Someone in line can stand by,** if the game wants anyone to: up to 5, as whoever runs it says. They come at the start, and play if someone who has a seat doesn't.
  - It's something they add to their place in line, so whoever runs the game has already accepted them where that's needed, and a seat that comes free sooner is still offered to them.
  - Everyone who's shown the listing sees how many stand by, and only whoever runs the game sees who. Those who stand by are shown the address of a game in person.
  - They can come into the room, where they're listed apart from the players. They aren't dealt in until whoever runs the game gives them a seat, before the game or in place of a
    player who's gone ([ADR 0067](0067-replacing-a-player.md)). Nobody's seat is given away by itself.
- **In the last day before a game starts, those who have a seat are asked whether they're still coming.** Whoever takes a seat in that day has said so by taking it.
  - Whoever runs the game sees who has said so. Nobody else does.
  - Not answering costs nothing, unless whoever runs the game chose for those seats to go. They then go 2 hours before the start, so there's time to offer them to someone else.
    The listing says so before anyone takes a seat, and everyone it can happen to is told when.
  - Moving the start asks everyone again. Nobody's seat goes within 2 hours of a change that could take it, and none goes if that would be after the start.
- **A listing says whether someone can still come once the game has started.** It keeps nobody out: whoever runs the game decides who's given a seat then.
- **Where whoever runs the game chooses who plays,** people can ask when it's full, and accepting them puts them on the waitlist.
- **Nobody's offered a seat once the game has started.** The listing then goes for those still waiting.
- **A game's room belongs to its listing.** Whoever runs the game can open it from 15 minutes before the start. It takes the accounts that have a seat or stand by and nobody else, and
  isn't opened to the rest of the space by its link or shown on the space's page. Someone who's in it stays in it when the listing goes, which is a day after the start.
- **They come in with their account's age,** and the name they gave for the game to start from. The room is for whom the listing was, and plays the game it said, as that comes.
- **Until the listing goes, a game that has started is still shown to those who have a part in it,** so someone who's late finds the way in.
- **Voice in it needs an account a day old,** or as old as the instance or the space says ([safety.md section 6](../design/safety.md#new-accounts-and-discord)). Someone newer
  can write, and is told why they can't talk. Nobody else is told.
- **The address of a game in person** is written apart from the listing, and shown to those who have a seat or stand by. It isn't searched, or kept with a report.

It's split into parts that each merge alone: seats and requests, the room, the waitlist's
offers, who's accepted at once and who's asked by name, standby, and reminders and check-ins.

## Consequences

- A guest can't take a seat, because there's nothing to keep it by. They couldn't see the listing either.
- Two people who've blocked each other can both have a seat, and the one who comes to the room second is kept out. Whoever runs the game sees a free chair, and isn't told why.
- Reminders need `COM6`'s notifications, so until then a game that's soon, a seat that's kept for someone, or being asked if they're still coming, is shown only in the app. Someone who doesn't look in time
  misses it, which is why an offer lasts as long as a day, and why seats go for want of an answer only where whoever runs the game chose that.

## Alternatives considered

- **Making whoever joins a member of the space.** One evening's game would show them its other members, and its members them.
- **A secret link for each player.** Links get passed on, and age and blocks belong to whoever's holding it.
- **Opening the room when the listing is made.** A room that nobody uses is deleted after some days, and this would keep one open for up to 90.
