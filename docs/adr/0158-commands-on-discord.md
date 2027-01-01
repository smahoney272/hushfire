# 0158. Commands typed on Discord

- Status: Accepted
- Date: 2026-12-30

## Context

[table.md section 4](../design/table.md#4-discord) has slash commands that start a game, and listings posted to a channel. [ADR 0111](0111-discord-voice-bot.md) has our bot use only Discord's web address, with no
connection kept open.

Discord can send each command to an address of ours. It signs what it sends, sends wrongly signed requests now and then to check that we refuse them, and gives us three seconds to answer
([its documentation](https://docs.discord.com/developers/interactions/overview), read on 30 December 2026).

## Decision

- **They're off until the operator turns them on,** with `[discord] commands = true`, which needs the bot. The server then tells Discord the commands and the address, so there's nothing to copy into Discord's
  settings.
- **Discord sends them to `POST /api/discord/commands`.** Anything without a good signature, or more than five minutes old, is refused before it's read.
- **`/play` answers with the way to open a room.** The bot doesn't open one, because a room has a leader who has said how old they are and agreed to the rules here.
- **`/games` lists the next five games in [the public feed](0150-public-feed-of-listings.md),** and exists only where the instance has one. Games for adults only are left out, since we don't know who's asking.
- **Only whoever typed a command sees its answer.**
- **A game's title is shown as plain text,** so that nobody can put a link, a mention or a style on someone else's Discord server.
- **We keep nothing of who typed what.**

## Consequences

- The instance has to be on the internet with HTTPS for them to work. While Discord can't reach it, the server tries again and its log says so.
- An application that already sends its commands elsewhere would have that changed, so an operator who has one makes another for their instance.
- The commands and their answers are in English, as emails are.

## Alternatives considered

- **Keeping a connection open to Discord.** It works behind a firewall, but only one of several servers could hold it, and it would carry far more than we need.
- **Opening the room for whoever typed it.** It saves a step for people who've signed in here with Discord, and does nothing for everyone else.
