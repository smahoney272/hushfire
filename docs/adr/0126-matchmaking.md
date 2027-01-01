# 0126. Matchmaking

- Status: Accepted
- Date: 2026-12-29

## Context

[community.md section 3](../design/community.md#3-the-directory) asks for queues for games that the rules run, so that people can play
without planning ahead. The [overview](../design/README.md) leaves out ranked queues, because split queues leave players
waiting. [ADR 0071](0071-rooms-without-a-narrator.md) has rooms the rules run, and
[ADR 0116](0116-joining-a-listed-game.md) has rooms that only some accounts can come into.

## Decision

- **Someone signed in chooses a game, whom to play among and a language, and waits.** They're put with people who chose the same three. Nothing else
  about them counts, and nobody is rated.
- **They wait only while the page is open.** It asks every 5 seconds how it's going, and the server gives up on someone it hasn't heard from for
  30 seconds. So the people who are put together were all there a moment ago.
- **A game goes as soon as it's full,** or once the last person it needs has waited 20 seconds. Whoever has waited longest goes first. Someone who can't
  play with those before them doesn't hold up the rest.
- **Two people with a block between them are never put together.** Each is told only how many people they'd play with now, which leaves the other out. Nobody
  is told who's waiting.
- **They're given a room of their own.** The first to come opens it and hosts it, as [ADR 0071](0071-rooms-without-a-narrator.md) says. Nobody else can come
  in, by its link or otherwise. The room's own checks are made again at its door: age, bans, blocks and names.
- **It's a room among strangers,** so voice in it waits as it does in a listed game's ([safety.md section 6](../design/safety.md#6-voice-and-video)).
- **Nobody is taken to the room by themselves.** They're told it's ready, and press a button. It can be gone to for 15 minutes.
- **It's there where games can be listed:** `online = "public"`, with accounts on. Teens only isn't offered, since nobody vetted looks after such a room.

What someone waits for is one row that the next wait replaces. It's deleted a day after they were last heard from, and is in the download of their account.

## Consequences

- A small instance has few people waiting at once. The page shows the listed games that start soon first.
- If some of those put together don't come, the game may have too few. The others can wait again, and nobody is brought in to fill the room.
- Someone who's told there are four, and knows that five are waiting, could guess that they and the fifth are kept apart. They'd have to know who's waiting some
  other way.
- A page in the background on a phone may stop asking, and its owner then stops waiting. The page says so when they come back.

## Alternatives considered

- **Waiting for any of several games.** It would fill games sooner. It can be added once there's a reason to, since a row can hold more than one.
- **Leaving out the language.** Queues would be shorter, and people might not understand each other, in games made of talk.
- **Putting people together by how well they play.** The overview leaves ranked queues out.
- **Keeping someone's place with the page closed.** The others would wait for people who've gone. It would need notifications, which come with `COM6`.
