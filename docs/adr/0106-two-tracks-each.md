# 0106. Each player speaks into one of two tracks, and their app locks the private one

- Status: Accepted
- Date: 2026-12-28

## Context

[ADR 0015](0015-one-routed-connection.md) has every player keep one voice connection for the whole game, with the server deciding who
hears whom. A prototype measured how LiveKit can do that, and what a player with a changed app
could find out.

In one LiveKit room, the server can hand a listener a track or take it away. But any listener who may subscribe at all can ask for a track
again, and in the trial a changed app heard a private conversation that way. LiveKit enforces a list of who may have a track only
when the speaker's own app sets that list. When the list on a track people already hear changes, their apps are told, which gives a
wake away.

## Decision

- **Every player always has two voice tracks:** one for the square and one for private talk. Both are there from the start for everyone, and send near silence when
  unused, so having them says nothing.
- **The speaker's app lets only the listeners the server names have the private track.** LiveKit refuses everyone else, whatever their app asks. The list starts empty, and
  is set before the track is published.
- **Going private moves the microphone from one track to the other.** The square hears someone stop talking, as at a real table. Nothing is sent to
  anyone who isn't in the talk.
- **The server works out what each app does,** from the channels the engine gives and who's in which side room: where the
  microphone goes, whom to let have each track, and whom to listen to. Each app is told only its own part, and only when that
  changes.
- **Nobody's app plays the square's track of someone who can't talk there,** as far as everyone knows. So a changed app can't talk in the square at
  night, or once its owner is dead. If someone has secretly been kept from talking, only their own app is told.
- **LiveKit is asked only to let people in and put them out.** The server doesn't give or take tracks there: that was slower in the trial, and a changed app
  gets round it.
- **The microphone stays off between one private talk and the next** until the app has sent the new list and a moment has passed, so the start of a sentence can't reach
  the last people it was allowed for.
- **Volumes are set on the listener's device.** The server never hears how loud someone has made the square.

## Consequences

- Who hears someone in private rests on that person's own app. A changed app can let more people hear its owner, who could tell them
  anyway. It can't let its owner hear anyone else.
- A block works the same way: each app leaves the other person off both its lists.
- Someone put out of voice could come back with the pass LiveKit renewed for them. Nobody's app has them listed, so they hear nothing and nobody hears
  them.
- If any two in a private place may not talk privately aloud, such as an adult and a minor, everyone there writes instead.
  They're told only that it's for writing. So does a channel that hides who writes, since a voice would tell.
- A provider needs lists that the speaker sets and the voice server enforces. Discord has nothing like that, so private things stay in text there, as
  ADR 0015 says.
- LiveKit's own events can change what they tell others in a new version. `apps/web/e2e-online/voice.spec.ts` runs the trial's checks against a real one, with every full check.

## Alternatives considered

- **A LiveKit room for each place,** considered before ADR 0015. The server's tokens alone keep people out, which is stronger. But a
  player needs a connection for each place, a token for a room can't be taken back when self-hosted, and going somewhere new took several times as long. If a
  LiveKit version ever broke the lists, this is what we'd do instead.
- **One track each, with its list changed as people move.** It takes no more to send, but everyone who could hear it is told that they can't any more.
- **The server's subscriptions alone.** A changed app hears everything.
