# 0157. Cameras in a room's voice

- Status: Accepted
- Date: 2026-12-30

## Context

[table.md section 8](../design/table.md#8-video-milestone-4) adds video to voice. A picture leaks more than a voice does. Someone talking to people the square can't hear is seen moving their lips,
and someone woken at night is seen looking at their screen. [ADR 0106](0106-two-tracks-each.md) already has the server say who has whose tracks.

## Decision

- **A camera goes only to the square.** There's no video in whispers, side rooms or a team's channel yet.
- **You see someone's camera only while you could hear them in the square,** as far as everyone knows. So a block, a Narrator's or moderator's limit and being dead stop a camera as they stop a voice.
- **Cameras sleep together.** While a game's square is closed, as at night, every camera is off, the Narrator's among them. They wake
  together. The app turns the camera itself off, so its light goes out.
- **Someone whose camera is on writes in private talk.** Nobody talks aloud in a private place while anyone in it has their camera on. It's told as any other place for writing is, and
  each person is told the rule before they turn theirs on.
- **Three have to agree.** The safety settings allow video for the room's audience, whoever leads the room lets it have cameras, which none does at first, and each person turns on their own.
  Coming into voice never turns one on.
- **The voice pass lets someone send a camera only where the safety settings allow video.**
- **Pictures are small.** Each app fetches a picture as large as it's shown, so only someone who has pinned a person gets a larger one. A camera that's off
  or asleep sends nothing.
- **Cameras are in people's seats as well as in a list.** The list has what you can do with each. Someone can have them only there, which is how it starts if they've asked for less motion.
- **Hiding someone's camera is done on your own device,** and they aren't told.
- **Nothing is recorded,** as with voice.

## Consequences

- Someone's app can tell whether anyone at all is watching them, and whether anyone has them large. It can't tell who.
- What's behind someone can be seen, unless they blur it ([ADR 0161](0161-blurring-a-camera.md)).
- Whoever is on camera and gets a private message can still be seen reading it. The rules can't stop that, so a table that minds plays without cameras.
- Someone who signs can be let have theirs on where the others have none ([ADR 0162](0162-signing-on-camera.md)).

## Alternatives considered

- **Pausing every camera when anyone goes somewhere private.** Everyone would know that someone had.
- **Turning off one person's camera when they go.** The same, and it says who.
- **Cameras in side rooms.** Two people would need another track, or one that moves as the microphone does. It came later, as one that moves ([ADR 0164](0164-cameras-in-side-rooms.md)).
