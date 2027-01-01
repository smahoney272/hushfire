# 0063. Text chat: who can read and write

- Status: Accepted
- Date: 2026-12-25

## Context

[ADR 0016](0016-pack-defined-channels.md) decided that packs define channels. It left open how a pack says who's in one, what
decides it during a game, and what keeps a channel from giving away something its players don't know. An empty graveyard
that gains a member in the middle of the night tells whoever is in it that they're dead.

## Decision

- **The engine says who can read and write in each channel, and never sees what they write.** It works it out from the
  game's state whenever it's asked, so there's nothing to keep in step and nothing in the log. The words are kept outside
  the log, like all free text ([ADR 0025](0025-free-text-in-prompts.md)).
- **A pack describes its channels with a few fixed words:** who's in it (everyone, the living, the dead, a team or a role),
  which of them can write, when (always, by day, at night or in named phases), whether it's anonymous, and whether each
  member has a private line of their own with the Narrator. A set in the ability language is there for the rest, and
  abilities can open, close and add people to a channel as before.
- **The fixed words go by what players have been shown, not by the truth** ([ADR 0040](0040-shown-alive-and-hidden-deaths.md)).
  Nobody joins the dead until the table is told they died.
- **Someone is in their team's or role's channel only if they have it and were told they have it.** Someone dealt a role they
  haven't seen isn't, so the channel can't appear before their card does. Someone who wrongly believes they're on the team
  isn't either: letting them in would show them who's really on it.
- **The Narrator reads and writes in every channel.** The app tells players so.
- **Nobody is told of a channel they aren't in.** ADR 0016 let a pack say whether others can see that a channel exists. There's
  no such setting: they can't.
- **A channel with everyone in it can be read by people in the room without a seat.** They already watch the public table.
- **A pack that declares no channels gets three:** a square for the living by day, which everyone reads, one for the dead, and
  each player's line with the Narrator. So every game can be played in text. A pack that declares any gets only its own.

## Consequences

- A pack that lets someone wrongly believe they're on a team shouldn't give that team a channel, because its absence would tell
  them. The same goes for changing someone's team without telling them. The pack guide says so.
- A compiled pack's format goes up to 9. Packs and saved games from before open as they did, with the three channels above.
- Setups and Narrators turn channels on and off as [ADR 0090](0090-turning-channels-off.md) says.

## Alternatives considered

- **Membership written only in the ability language.** It can say anything, but reads the truth, so a pack's author would have
  to remember every time that a hidden death or an unseen role mustn't show. The usual channels have to be safe without
  that.
- **Letting someone who wrongly believes they're on a team into its channel.** It keeps their belief whole and ruins the
  game for the real team.
- **Channels as part of each player's view.** It would tie chat to the game's updates, and in-person games, which have no
  chat, would carry it too.
