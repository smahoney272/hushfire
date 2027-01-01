# 0167. Chapters, news and pointing things out on a stream

- Status: Accepted
- Date: 2026-12-31

## Context

[table.md section 9](../design/table.md#9-streaming) has more for someone who puts a game on a stream than the [overlays](0165-overlays-for-streams.md): cards at dawn that recap the night, a commentator who can mark the seat circle, and stream markers made from the log.

## Decision

- **An overlay can show what has just happened.** It's what everyone in the game was told, on a card that leaves 15 seconds after the last of it. What had happened when the overlay opened isn't shown. A card comes in from above, unless the device asks for less motion.
- **Whoever watches can point things out on their own overlays:** players who stand out, and arrows between them. It's in place of a role for commentators, as anyone who can put the game on a stream can talk over it.
  - Only they are sent it. Nobody in the game is told, so it can't be used to signal to a player who isn't watching the stream.
  - It's seats and arrows and never words or drawings, so there's nothing for a moderator to read.
  - It lasts until the game ends, and isn't kept.
- **Someone who was in a game can list its chapters for a video,** from its recap ([ADR 0152](0152-recaps.md)). They're when each phase began and when the reveal was shown. They say when their video began, and the list is made on their device in the form video sites read.
- **Only those who were in the game get the times.** They saw them pass. A recap leaves out how long anyone had, and still does.

## Consequences

- Someone who only watched a game has no recap of it, so whoever streamed it that way gets its chapters from someone who was in it.
- A player who watches a stream of their own game sees what's pointed out on it. That's between them and the streamer, as with anything said on a stream.
- News on a stream comes with the game, not with the picture. Someone who delays their picture has to delay the overlay in their streaming program too.

## Alternatives considered

- **Sending marks to Twitch or YouTube as they happen.** It would need the streamer's account there, and work on one site at a time.
- **Drawing freely on the circle.** It'd have to be moderated as pictures are, and couldn't be put in words for people who can't see it.
