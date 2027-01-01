# 0107. Controls over voice

- Status: Accepted
- Date: 2026-12-28

## Context

[ADR 0106](0106-two-tracks-each.md) gives each player two voice tracks and has the server say who listens to whom. [safety.md section 6](../design/safety.md#6-voice-and-video) lists what players,
the Narrator and moderators must be able to do about voice. Some of it only one person should notice, some has to hold against a changed app, and the
chat already has mutes ([ADR 0064](0064-chat-in-rooms.md), [ADR 0065](0065-moderating-chat.md)) that people will expect voice to match.

## Decision

- **Turning someone down or muting them for yourself happens on your own device.** The app goes on listening and plays them at no volume, because to stop
  listening would be told to the other person's app. It's kept until the tab closes, for that room.
- **Holding a button or a key to talk is each player's choice,** or the room's for everyone. The app does it, so it's a rule of
  the table and not a safety measure. No key is set until someone chooses one, and it does nothing while they write.
- **The Narrator can have someone only listen, or keep them out until the game is over.** Nobody's app listens to them, so a changed app of theirs gets
  nowhere. Someone who can only listen can still answer the Narrator in a private talk, as someone muted in chat can still write to them. Each
  change goes in the audit log.
- **A moderator can mute someone in voice for some days, or take them out of one room's voice.** Nobody hears someone they've muted, not even the Narrator, as in chat. Both are offered
  only about someone who has come into the room's voice.
- **What someone may do is told to them and to whoever runs the game.** The Narrator is told only of their own limits, not a moderator's.
- **Whoever blocks someone is told that neither will hear the other.** The other person isn't told.

## Consequences

- When someone is muted, everyone else's app stops listening for them, so a changed app could tell. Those at the table would notice the silence too.
- Someone put out of voice still sits at the table, writes and plays.
- The Narrator can't tell a moderator's mute from someone who's quiet, as with chat.
- Someone kept out of voice for a game is let back in when the room goes back to its lobby.

## Alternatives considered

- **Taking away the right to send at the voice server.** It would save the sound being sent at all. It takes a call to LiveKit for each change, which the trial
  found slow, and nobody hears them either way. Someone kept out is put out there too.
- **Giving the host of a game without a Narrator these controls.** A host is one of the players, so muting another could win them the game. They can lock or close the
  room, as now.
- **A list of everyone who's muted, for the table.** It would shame someone for no gain.
