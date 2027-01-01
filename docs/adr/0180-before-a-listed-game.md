# 0180. Before a listed game

- Status: Accepted
- Date: 2026-12-31

## Context

[community.md](../design/community.md) has more for the time between finding a game and playing it than was built: a badge for games that are streamed, games a space features, a calendar file with reminders, and a primer and a microphone test in the lobby. A streamed game shows everyone in it to strangers, and nobody can pay for a place in the directory, so the first two need rules.

## Decision

### Streamed games

- **Whoever lists a game can say where it's streamed.** Everyone who's shown the listing sees that before they take a chair.
- **It can't be added once someone has a chair,** because they took it without knowing. The address can change, and it can be taken off.
- **Only for adults,** unless the instance lets games with someone under 18 in them be broadcast. It follows the setting that [overlays](0165-overlays-for-streams.md) do.
- **"Live now" goes by time.** It shows from the start for as long as the game was to last, and an online game has to have opened its room. We don't ask the streaming site, which would need an account there for each one.
- **A live game stays in the directory** for people who aren't in it, who can watch but not join.
- The address works as a link for the same people a [host's own links](0137-pages-for-hosts.md) do.

### Featured games

- **Whoever changes a space's or a group's settings can feature up to three of its games.**
- **They come first on the space's own page,** which now lists its games to come, and say who features them.
- **They don't move in the directory.** The order there stays about the game and what someone asked for.

### Getting ready

- **The calendar file has a reminder** an hour before, or when someone chooses, or none. Searches kept as a calendar have none, as they're full of games the person hasn't joined.
- **The microphone test runs on the person's device alone.** Nothing is sent or recorded. It shows how loud they are and says when it has heard them.
- **A pack says how its games are played** in a few sentences, in the `.help` of its `pack-name`. The lobby and a game's listing show it with what's true of every game. A pack without one shows only the rest.
- **A role without a picture has a mark:** its initials in a shape its team shares. The name is always beside it, so the mark says nothing on its own.
- **Published setups can be found by age rating,** which is their game's.

## Consequences

- A stream that ends early, or never starts, still says it's live until its time is up.
- Someone may stream a game whose listing doesn't say so. That can be reported.
- What people hear themselves through isn't tested, only whether they can be heard.

## Alternatives considered

- **Asking Twitch or YouTube whether a stream is live.** It would be right more often, needs an account and a key on each site, and tells them about the instance's games.
- **Asking each player to agree to a stream that's added later.** One person saying no would have to stop it or leave, and it wouldn't be clear which.
- **Featured games first in the directory too.** Every space would feature its games, and the order would mean less.
- **Playing a recording back** to test the microphone. It says more about how someone sounds, and takes longer than seeing that it works.
