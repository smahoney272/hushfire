# 0187. Roles in a space that follow a Discord server's

- Status: Accepted
- Date: 2027-01-01

## Context

[community.md section 2](../design/community.md) has a space's roles follow those of a Discord server. A club that already has a role there for the people who run its games shouldn't have to keep the same list twice.

A role in a space can let someone read reports of abuse, and notes about its members. Anyone who may give out roles on a Discord server could then let themselves in, and so could whoever breaks into one of their accounts.

It can also give someone away. Whoever gives a role to one person on Discord, and sees who gets one in the space a little later, knows which Discord account is theirs. People can be in a space under another name.

Only roles that at most run games can follow.

## Decision

- **Only roles for playing and running games can follow:** a Narrator, and a role the space made that can at most run games. One that says the space trusts somebody can't, since that's for a person to say.
  A role that follows can't be changed to do more until it stops.
- **A space's owner turns it on,** as they choose everything else about its roles, on a Discord server where they manage roles and our bot is. They choose one Discord role for each of the space's that follows.
- **Each person chooses for themselves, and it's off until they do.** They have to be in the space already, and sign in with Discord too. The app tells them first that others may be able to work out which Discord account is theirs.
- **It takes back only what it gave.** We keep which roles came from Discord. Someone who loses the role there, leaves that server, stops signing in with Discord or turns it off loses the role here, unless somebody gave it to them by hand.
- **What's done by hand wins.** A role taken away by hand stays away while they keep it on Discord.
- **We ask Discord about each person once an hour,** and within a minute or so of when they turn it on or the owner changes it. Asking about one person needs none of Discord's privileged access, which being told of changes would.
- **If the bot is shut out, everyone keeps what they have,** the owner is told, and it tries again each hour.
- **Teens-only spaces can't use it.** An adult with a role gets into one of those, so a person has to give it.
- **The space's log has each role it gives and takes,** as done by the server.

## Consequences

- Whoever can give out the role on Discord can let people run games in the space.
- Someone can keep a role here for up to an hour after losing it there. Anyone who gives out roles in the space can take it away at once.
- A role that came from Discord isn't marked as such in the list of members, since that would say who has a Discord account.
- If the operator turns the bot off, roles that came from Discord stay. The operators' guide says to stop it in each space first.

## Alternatives considered

- **Having every role follow.** It's the least work for a club, and it would leave who reads reports to Discord.
- **Turning it on for everyone at once.** More people would have their roles without doing anything, and it would give away their Discord accounts without asking.
- **Roles in the space setting those on Discord.** The bot would need a place above those roles there, and that server's own team may not want it.
