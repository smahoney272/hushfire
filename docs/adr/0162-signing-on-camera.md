# 0162. Signing on camera

- Status: Accepted
- Date: 2026-12-31

## Context

Someone who signs needs to be seen to take part in a game that's talked aloud. [table.md section 8](../design/table.md#8-video-milestone-4) has the Narrator let them, even where the others have no cameras, and shows them to everyone. [ADR 0157](0157-cameras.md) has the rules for cameras.

Joining voice also needed a microphone, which someone who signs may not have.

## Decision

- **Whoever runs the game or leads the room lets someone sign.** They turn on their own camera, as anyone does. Being let turns nothing on.
- **It holds whatever the room's rule for cameras is,** and not where the safety settings allow no video.
- **Everyone's shown them first and large,** and told in words that they're signing. Each person can make them smaller or hide them.
- **Everything else is as for any camera.** It sleeps at night with the rest, and someone on camera writes in private talk.
- **It isn't kept.** It can say something about someone's health, so it's gone when the room is closed or the server restarts, and whoever runs the game lets them again.
- **Anyone can join voice without a microphone,** and isn't asked for one.

## Consequences

- In a room for people under 18, where video is off by default, nobody can sign until the operator allows video there. An operator might want to allow signing alone, which would be another safety setting. We leave that for the owner.
- Everyone in the room is told who may sign.

## Alternatives considered

- **Letting people say for themselves that they sign.** Then anyone could have a camera where the room has none.
