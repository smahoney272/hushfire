# 0111. The Discord bot moves people between channels that everyone may see

- Status: Accepted
- Date: 2026-12-30

## Context

A group that already meets on Discord can keep talking there while they play in the app ([table.md section 4](../design/table.md#4-discord)).
Discord shows who is in each voice channel, and has no way for one listener to be refused another's voice, so
[ADR 0106](0106-two-tracks-each.md) can't be followed there.

What [Discord's documentation](https://docs.discord.com/developers/intro) says, read on 28 December 2026:

- A bot can move someone who's already in voice. It can't bring anyone in.
- A server mute can't be set or lifted for someone who isn't in voice. A person who leaves while muted stays muted
  everywhere on that Discord server until somebody lifts it.
- A bot can only allow or deny a permission that it has itself. Changing a channel's permissions needs "Manage Roles".
- A bot can make 50 requests a second in all, and must wait when it's told to.
- Buttons and slash commands can be sent to a web address, signed, with no connection kept open.

It doesn't say whether taking away "Speak" stops someone who's already in the channel, so we tried it on 30 December, on a test Discord server
with two people in voice, one of them the server's owner:

- **Someone moved to a channel where nobody may speak can't,** and can again once they're moved back.
- **The server's owner can still speak there.** A server mute stops them, and lifting it lets them speak again. We didn't try an administrator who isn't
  the owner, but Discord's documentation says that channel permissions don't hold them either.
- **Taking "Speak" from someone already in the channel did nothing until they were moved out and back,** and neither did giving it back.
- **A move usually took about half a second,** and 1.4 seconds at worst. Discord allowed about 10 moves in 10 seconds for the whole server, then made us wait 8 seconds.

## Decision

- **Where the bot puts people depends only on what everyone at the table has been told:** the phase, and who is in each visible room. It's worked out from
  the public view of the game, so nothing hidden can reach Discord by mistake. A test holds it to that.
- **Everything private is written,** in the app. That's wakes, teams, talks with the Narrator, whispers to a neighbour and hidden rooms.
- **At night everyone moves to one channel where nobody can speak,** and back to the square at dawn.
- **Only the server's owner and administrators are server-muted at night,** in the same request that moves them, as nothing else stops them. Nobody else
  is, so nobody else can be left muted by leaving, or by our server stopping. Whom we've muted is kept, so that it's lifted at dawn, when the game ends,
  when they next come into voice, or once our server is back. They're told before the game that this will happen, and how to lift it themselves.
- **Limiting one person means changing their permission, then moving them out and back.** The Narrator is told that others see them move.
- **A move that has to wait doesn't hold anyone up.** With more than 10 people the rest follow some seconds later. At dusk those who are woken first don't go
  first, as the order would give them away: it's by seat.
- **The bot makes its channels once for each game,** in a category of its own, and deletes only those. It never touches another channel.
- **A visible room is a voice channel only if everyone in it may talk privately aloud** by the instance's rules. Otherwise they write there, as with
  LiveKit, and are told only that it's for writing. Everyone in it has to be moved by the bot as well, and there have to be two of them. Only the bot brings people into
  it.
- **Whoever the square doesn't hear, as everyone knows, can't speak in it there,** such as the dead. It's done as limiting one person is.
- **Whoever chooses the server can keep the channels to those who play.** The bot makes a role that shows them and gives it to whoever it moves. It isn't the default, since nobody
  can find the channels until they've asked the bot to move them.
- **The bot says in the square's chat when the game begins, when night falls, when day comes and when it's over,** which everyone at the table is told. It notifies nobody, and
  mentions nobody.
- **A person is matched to a Discord member by signing in with Discord,** never by name. Anyone who hasn't is told how to, and plays on in writing.
- **The game never waits for Discord.** If a move fails or Discord is slow, the app shows where to go and the game carries on.
- **It uses Discord's web address for everything,** with no connection kept open and no privileged access.
- **An instance has its own Discord application.** The bot's token is read from the environment and is never logged.

## Consequences

- With more than 10 people, some can still talk in the square for up to 10 seconds after night falls, and wait as long at dawn.
- The bot needs "Move Members", "Mute Members", "Manage Channels" and "Manage Roles". It asks for "Send Messages" too, and can do without it.
- Someone who leaves voice while they're server-muted stays muted across that Discord server until they come back into voice, or lift it.
- Discord shows everyone in the server who's in each of the game's channels. That's no more than the table knows, but it's told to people who aren't playing,
  unless the channels are kept to those who play.
- Someone can leave the night channel for any other channel and talk there. The bot can't prevent it, as nobody can at a real table.
- If a moderator or the Narrator quietly limits someone's voice, Discord shows it to others. The Narrator is told so first.
- Everyone can see that people in a visible room weren't given a channel. If all of them use the bot, that says that two of them may not talk aloud in private, though
  not which.
- Discord's own rules, reports and age checks cover what's said there. Reports in the app can't say who spoke when.

## Alternatives considered

- **Server-muting everyone at night,** as table.md first said. It needs no second channel, but leaves people muted when they leave, and when our server stops.
- **A hidden channel for each team at night,** as research 04 suggests. Everyone would have to move into one so that nothing shows, and one mistake with a permission
  would give a team away.
- **The bot carrying the sound itself.** Our server would receive everything anyone says, for no gain that a game needs.
