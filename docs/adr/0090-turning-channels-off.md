# 0090. Turning a game's channels on and off

- Status: Accepted
- Date: 2026-12-27

## Context

Packs define their channels, and [ADR 0016](0016-pack-defined-channels.md) says that the setup and the live game may adjust them. Some
groups play without a chat for the dead, or have the werewolves agree by pointing alone.

## Decision

- **A setup turns channels on or off** with `channels: { dead: false }`. A pack can declare one that starts off, with `off: true`, for
  setups or Narrators to turn on. It can do the same with the usual channels of a pack that declares none.
- **A Narrator turns them on and off during a game,** from the chat. Their choice counts before the setup's, holds for the rest of the
  game and is taken back like any other change.
- **Nobody is in a channel that's off.** Like any channel they've left, it goes from its members' screens, with what was written in it, and nobody can write there. The
  Narrator still sees it, marked as off, and can read it. When it's on again, everyone in it reads again what they could before.
- **On and off is all there is.** Neither a setup nor a Narrator can change who's in a channel, so one team's channel is
  never opened to another by mistake.
- **Players' own lines to the Narrator can't be turned off.** Someone may need theirs for help.
- **Nothing is announced.** Whoever is in a channel sees it go. Saying so to the table would tell everyone that a private one exists,
  which nobody is told ([ADR 0063](0063-text-chat.md)).
- **In a game run by the rules, only the setup decides.** Its host is a player, who shouldn't choose who can talk.

## Consequences

- An ability can still close a channel that's on. One that opens a channel can't open one that's off.
- Changing a setup's channels makes a minor release, like its other settings.
- The compiled form only gains fields that are left out when they aren't used, so packs that don't use this compile as they did.

## Alternatives considered

- **Stopping people writing, and leaving what's there to read.** The werewolves would go on seeing a plan the Narrator meant to
  close, and a channel nobody can use would sit there all game.
- **Letting the Narrator change who's in a channel.** Silencing someone and changing their role already do that, with their meaning
  clear to everyone.
