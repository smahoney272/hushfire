# 0164. Cameras in side rooms

- Status: Accepted
- Date: 2026-12-31

## Context

[ADR 0157](0157-cameras.md) shows cameras to the square alone, so someone on camera can only write in private. [table.md section 8](../design/table.md#8-video-milestone-4) lets a group choose where there's video, such as only when two people talk by themselves.

## Decision

- **Whoever leads the room can let people in a side room see each other,** with or without cameras in the square. It's off to begin with, and only where the safety settings allow video.
- **A camera goes with its owner.** Those in the side room see it and the square doesn't. They talk aloud there, since the square can't see them doing it.
- **It turns on what everyone can see:** who's in a side room with someone. If the Narrator secretly pulls a player out of one, the square doesn't get their picture back.
- **Everywhere hidden is as it was.** On camera, someone writes with their team, in a talk with the Narrator, or in any other private place. All cameras sleep at night.
- **It's the camera's one track.** The voice server is told that other people may have it, as it is for the microphone's two.

## Consequences

- If two people in a side room may not talk aloud, nobody there sees anyone either.
- For a moment as someone goes, the square may still see them. Everyone's told that they went, so it says nothing new.
- Whispers to a neighbour stay in writing, as in [ADR 0106](0106-two-tracks-each.md), so there's no video for them.

## Alternatives considered

- **Cameras wherever there's voice.** A camera that vanished from the square would say that its owner had gone somewhere hidden.
