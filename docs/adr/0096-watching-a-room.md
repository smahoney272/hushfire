# 0096. Watching a room from a link

- Status: Accepted
- Date: 2026-12-27

## Context

Watching a private room works as follows
([screen-format section 1](../design/screen-format.md#viewers-without-a-seat)): from a separate link, off by default, with
public facts only and no chat between them. Whoever runs the room sees their names, and players see how many there are.

## Decision

- **Whoever leads the room turns watching on,** which makes a link, and off, which ends the link and sends everyone watching away.
  Turning it on again makes another link.
- **The watch link never leads to the invite link.** It's a random token of its own. The page, the connection and everything
  someone watching is sent use it in place of the room's id, which is what invites people to play.
- **Someone watching is in the room as a watcher, never a player.** They come in through the same checks as players: age and
  audience, the lock, blocks, bans, names, and membership in a space or group. They get the public view and read what everyone in the room
  can read. What they send is refused unless it's on a short list: reporting, blocking, reading back, choosing a new name after a
  moderator took theirs, and leaving.
- **Everyone is told that people can watch, and how many are.** Only those who run the game are told who and are given the link.
  Reporting or blocking a watcher by number, or taking their name, tells a player nothing about whether they're there.
- **At most 20 people watch a room at once.** They don't count towards the players.
- **An in-person game's room can't be watched from a link.** Its shared table display already shows the public view.

## Consequences

- A watcher's name can be the same as that of a player who joins later. Only those who run the game see both.
- A watcher who wants to play needs the invite link, and joins again. Whoever runs the room can't seat them or give them the game to
  run.
- An account's list of rooms leaves out those it only watches, so another device needs the link again.
- Public games' spectators, following a player and the delayed truth are separate work, and can build on the same part.

## Alternatives considered

- **One link, with a choice to play or watch.** Anyone invited to play could pass it on for others to watch.
- **Watching without a name.** Nobody could then tell who to send away.
- **Keeping watchers out of the room's list of people.** Every check on joining, and every rule about who can be reported, blocked or
  removed, would have been written twice.
