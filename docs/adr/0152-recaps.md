# 0152. Recaps: looking back on a game that's over

- Status: Accepted
- Date: 2026-12-30

## Context

[community.md section 6](../design/community.md#6-history-and-stats) gives every finished game a recap for its players, and whoever its space allows. [ADR 0151](0151-your-games-and-what-others-see.md)
keeps a summary of each game, which has who won and nothing of how. The rest is in the room's log, and a room is deleted 30 days after it was last used.

## Decision

- **A recap is what everyone in the game was shown once it was over:** the reveal, and everything that happened in public. It's worked out from the log by the same code as the room's own screen, so
  it can't show anything that didn't ([ADR 0079](0079-the-end-of-game-reveal.md)). Written words, chat and whispers aren't in it.
- **A copy of the log is kept with the summary,** under the same conditions: once the reveal has been shown, and while anyone in the game keeps theirs. Everything anyone wrote is left out of the copy.
- **Where anyone under 18 could be, it's kept for 90 days.** Then only the summary is left. That's any game but those in rooms for adults only.
- **Each seat's number is kept with its line,** which ADR 0151 left out, because a recap says who was who. Leaving a game empties the seat for everyone, as before.
- **Each space chooses who can look back:** nobody, those who were in a game, or every member. It starts with those who were in it. Choosing nobody deletes what's been kept. For a game in a group,
  members are the group's.
- **Members see only games whose players were told so first.** The lobby says it. Turning it on doesn't open up older games.
- **Seats are named by what the person looking calls people:** a friend, or a member of a space they share. Anyone else is a seat number. Someone who wasn't there is told a name only if that person
  lets them see which games they play, so a minor isn't named by default.
- **It's reached from your own games or the space's page,** and there's no address for anyone else.

## Consequences

- A recap can be read as long as a newer version can replay the log. One that can't be is treated as gone, and says nothing else.
- The copy has things its players never see, such as who had extra time to answer. The server never sends the copy itself, and the privacy template says it's kept.
- A game takes tens of kilobytes instead of a few hundred bytes.
- The Narrator's notes and sharing a recap with anyone are in [ADR 0156](0156-sharing-a-recap.md), and the replay is in [ADR 0153](0153-replays.md).

## Alternatives considered

- **Keeping the finished recap instead of the log.** It holds less, but every later change to the screen would have to read every old shape of it, and the replay needs the log.
- **Showing members every game.** People play differently when they know others will read it, so they should know before and not after.
- **Keeping rooms for longer.** A room has names, chat and guests in it.
