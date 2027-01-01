# 0144. A listing's template is published without its area or whose it is

- Status: Accepted
- Date: 2026-12-30

## Context

Someone who lists games can keep a listing as a template, and share it in their space ([ADR 0140](0140-listing-templates.md)).
[community.md section 8](../design/community.md#8-creator-tools) wants them published for everyone too, under the same rules as setups ([ADR 0142](0142-publishing-setups.md)).
A template differs from a setup in one way that matters. It has its writer's own words in it: a title, what to expect and up to a few questions.

## Decision

- **Whoever can list a game in a space can publish a template,** from where they keep one. They're adults, unless the instance lets under-18s list.
- **Whoever runs games in any space sees them,** if the game can be played there. Other people aren't shown them.
- **Its words are checked as they would be where under-18s are,** even if it came from a space for adults.
- **The area is left out,** so it says nothing of where its writer lives.
- **Nobody is told who published one.**
- **It's reported as a setup is,** to the instance's team. They can hide it, and undo that.
- **Someone can have 20 published,** and the last 50 are shown.
- **The operator's `published_setups` covers both.**

## Consequences

- A published template goes when its writer's account is deleted, since the words are theirs. A published setup stays.
- While one is hidden, its writer can't publish another by the same name.
- A listing made from one is checked where it's listed, as any other is.
- With more than 50, the older ones can't be found. Searching them, as setups can be, waits until there are that many.

## Alternatives considered

- **Putting them in the setup directory.** They're used by different people, in a different place, and few who start a room will ever list a game.
- **Saying who wrote one.** A good host might like the credit. It would also tell strangers about someone they have no other tie to.
