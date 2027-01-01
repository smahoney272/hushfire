# Talking on Discord

A group that already meets on Discord can keep talking there while they play. Your instance's bot makes voice channels for the game on their Discord server
and moves everyone between them. It's off until you turn it on.

## What to know first

- **Discord shows who is in each channel,** to everyone on that server who can see it. The bot only acts on what the whole table knows, so nothing hidden
  shows. Everything private is written in your app.
- **Side rooms are channels too,** which only the bot brings people into, when everyone in one uses the bot and may talk aloud in private. Otherwise they write in
  your app. A server's owner and administrators can walk into any channel.
- **The dead, and anyone the Narrator limits, can't speak in the game's square.** The bot moves them out and back to do it, which others see.
- **At night the bot moves everyone to a channel where nobody can speak.** Discord doesn't hold a server's owner and administrators to that, so the bot
  server-mutes them for the night and lifts it at dawn. If one leaves voice first, the bot lifts it when they come back.
- **Whoever chooses the server can keep the channels to those who play.** The bot then makes a role called "Playing" that shows them, gives it to each person who has it move them,
  and deletes it at the end. The server's owner and administrators see every channel.
- **What's said there is on Discord,** under Discord's rules. Reports in your app can't say who was talking, and a moderator who mutes someone's voice here only stops them talking in the game's own channels.
- **A Discord server allows about 10 moves in 10 seconds.** With more people than that, some follow a few seconds later.
- **Only someone who manages channels on a Discord server can choose it,** and each person chooses whether the bot moves them.

## Set it up

You need [Discord sign-in](../../deploy/README.md) first, since that's how the bot knows who someone is.

1. **Open your application** in [Discord's developer portal](https://discord.com/developers/applications), and choose **Bot**.
2. **Choose Reset Token,** and set the token as `DISCORD_BOT_TOKEN` for the server. It lets whoever has it act as your bot, so keep it out of your
   instance file.
3. **Leave the privileged intents off.** The bot needs none of them.
4. **Turn it on** in your instance file:

   ```toml
   [discord]
   client_id = "123456789012345678"
   bot = true
   ```

5. **Restart the server.** Its log says "the Discord bot is let in".

Whoever leads a room then finds **Talk on Discord** in it, with a link that adds the bot to a server they manage. It asks for eight permissions: View Channels,
Manage Channels, Manage Roles, Connect, Speak, Mute Members, Move Members and Send Messages. The last lets it say in the channel's chat when night falls and day comes, and it can do without. It needs Speak and Manage Roles because Discord only lets a bot take away
a permission that it has itself.

## Commands

People on a Discord server that has your bot can type `/play` for the way to open a room. If your instance has a [public feed](../adr/0150-public-feed-of-listings.md), they can
type `/games` for the next games in it, without those for adults only. Only whoever typed a command sees its answer.

Turn them on under `[discord]`:

```toml
commands = true
```

Discord sends each command to `/api/discord/commands` at your instance's address, so that has to be on the internet with HTTPS. The server tells Discord the address
and the commands as it starts, and there's nothing to set in the developer portal. Its log says "people can type the bot's commands on Discord" once Discord has taken them.

If your application already sends its commands somewhere else, make another application for your instance: this one replaces that address and every command it had.

## Listed games

If your instance lists games, whoever changes a space's settings can have them posted to a channel, under **Games on Discord** on its page. They need to manage channels on that Discord server, and the bot
needs to see the channel and send messages in it.

The bot keeps one post for each game and brings it up to date every minute. [ADR 0159](../adr/0159-listings-on-discord.md) says what's in one and which games are never posted. Turning the bot off leaves its posts on
Discord, so stop posting on each page first.

## Roles

A space's owner can have some of its roles follow a Discord server's, under **Roles from Discord** on its page. They need to manage roles on that Discord server, and the bot needs to be on it. It needs no permission there for this.

Only roles that at most run games can follow, and each person chooses whether theirs do. The bot asks about each of them once an hour. [ADR 0187](../adr/0187-roles-from-discord.md) says what happens when roles are changed by hand.
Turning the bot off leaves the roles that came from Discord, so stop it on each page first.

## News

Once the bot is on, people who sign in with Discord can have their news sent to them there in place of email. There's nothing to
set up. They have to be on a server that the bot is on, and let that server's members message them. Discord sees what the messages
say, so say so in your privacy notice ([its template](templates/privacy.md) does).

## If something's wrong

| What you see                             | What to check                                                                                                  |
| ---------------------------------------- | -------------------------------------------------------------------------------------------------------------- |
| The log says the bot isn't let in        | The token is the bot's, not the client secret, and hasn't been reset since.                                    |
| A Discord server isn't in the list       | The bot is on it with every permission above, and the person manages channels there with the account they use. |
| The bot can't make a side room's channel | The Discord server has fewer than 500 channels, and the bot still has every permission above.                  |
| The bot doesn't move someone             | They're in one of the game's own channels. It leaves anyone who's somewhere else alone.                        |
| Someone is still server-muted            | They come into voice again, and wait a minute. Or anyone who can mute members lifts it by right-clicking them. |
| Nobody can type the commands             | The log says why Discord didn't take them, and the server tries again within the hour.                         |
| Channels are left behind                 | The bot deletes them a day after the room was last open. You can delete them yourself.                         |

## What hasn't been tried

We tried moving, muting and keeping one person from speaking on a real Discord server with two people. We haven't tried moving people into a side room's channel there. Whole games, the commands, posting listed games, roles and sending news have only been tried against a stand-in for Discord.
