# 0159. Listed games posted to a channel on Discord

- Status: Accepted
- Date: 2026-12-31

## Context

[table.md section 4](../design/table.md#4-discord) and [community.md section 2](../design/community.md) have our bot post a space's listed games to a Discord server.

Like [the public feed](0150-public-feed-of-listings.md), it tells people we know nothing about. We can't see how old they are or whom anyone has blocked. Unlike the feed, it goes to one place that the space picks, and we can take a post back.

## Decision

- **Whoever changes a space's settings chooses one channel,** on a Discord server where they manage channels and our bot is. It's off until then, and doesn't need the public feed.
- **The bot writes a first message as it's chosen.** If Discord refuses that, the channel isn't kept.
- **It keeps one post for each game to come, up to 20.** A post says the game's title, when it starts, how many chairs are free, whether it's for adults only and whether it costs something, with a link to its page.
  It names nobody, and mentions nobody.
- **It leaves out what the feed leaves out:** games of a teens-only space, those run by someone under 18, those in person, and those only for people who were invited.
- **Games for adults only go just to a channel that Discord marks as age-restricted.** We ask each time there's one to post.
- **Whoever lists a game there is told** before they do, on the form.
- **Posts are brought up to date each minute.** One goes when its game starts, is taken down or could no longer be listed, or when the space stops. One that somebody deletes on Discord stays deleted.
- **If the bot is shut out, the settings page says so,** and it keeps trying.

## Consequences

- People can copy or screenshot a post before it goes.
- The space stays joined to the channel when whoever chose it leaves the space or stops managing the Discord server. Anyone who changes the space's settings can stop it, and whoever runs the Discord server can keep the
  bot out of the channel.
- Turning the bot off for the whole instance leaves its posts where they are. The operators' guide says to stop posting first.
- Posts are in English, as emails are.
- Roles that follow a Discord server's, which the design also has, are in [ADR 0187](0187-roles-from-discord.md).

## Alternatives considered

- **Posting everything in the feed to one channel for the whole instance.** It's less to build, and no space would have chosen it.
- **A webhook that someone pastes in.** It needs no bot, and it's a secret for us to keep that anyone who has it can post with. It also doesn't show that whoever pastes it runs the server.
