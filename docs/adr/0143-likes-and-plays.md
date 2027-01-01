# 0143. A setup is liked by accounts that have played it, and counted by what's played

- Status: Accepted
- Date: 2026-12-30

## Context

The setup directory ([ADR 0142](0142-publishing-setups.md)) can be put in order by likes and by how often a setup is played.
[community.md section 8](../design/community.md#8-creator-tools) says likes come from accounts that have played or run it, once each.
The server sees online games end. A game played in person stays on its device.

## Decision

- **A setup is known by what's played,** not by its name: the game, its rule changes and what's changed of its roles. Someone who builds the same thing for themself and plays it counts too.
- **An online game counts once, when it's over,** if anyone with an account played or ran it. Undoing its end and ending it again doesn't count twice.
- **Only setups in the directory are noted:** those games come with, and those published when the game ends. Nothing is kept of any other.
- **Accounts that held a seat or ran the game can like it from then on,** and change their mind. Anyone else can't, and isn't offered it.
- **Everyone sees how many games and how many likes.** Nobody is told who.

## Consequences

- The server keeps which published setups an account has played. It's in their download, and goes with their account. Their likes go with it.
- Taking a setup out forgets both counts. One a moderator hides keeps them, in case that's undone.
- If the same setup is published again under another name after that, it has the counts it had.
- Games in person don't count, and playing one doesn't let anyone like it.
- Someone could play empty games to raise a setup. It takes a whole game with enough players each time, and nothing is won by it.

## Alternatives considered

- **Counting people rather than games.** It's harder to raise, but a group that plays the same setup every week says something a single game doesn't.
- **Asking for a like as the game ends.** It would reach more people. That moment already has thanks and making friends, so the directory comes first.
- **Stars or dislikes.** A setup with one bad mark on a small instance would tell whoever published it a good deal about who gave it.
