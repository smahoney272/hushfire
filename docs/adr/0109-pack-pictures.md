# 0109. Pictures from packs an operator installed

- Status: Accepted
- Date: 2026-12-28

## Context

A pack can have an icon for each role, described in words ([game model section 8](../design/game-model.md#8-game-packs)). The compiler checks them, but the server
hasn't kept them ([ADR 0100](0100-installing-packs.md)), so no screen could show one. The role sheet and the tokens to print are meant to, where the licence allows.

Spaces add packs of their own, and nobody looks at those first. [ADR 0060](0060-uploaded-photos.md) covers why other people's pictures are the riskiest thing to host.

## Decision

- **Only a pack an operator uploads for the whole instance has its pictures kept and shown.** Checking it shows the operator each picture and its description before they install it. A space's own pack
  is played without, and whoever adds it is told so. So is one an operator offers to everyone at a space's request, until they upload it themselves.
- **A pack's licence covers its pictures.** An instance accepts a pack's licence or refuses the whole pack, so nothing more is checked.
- **Each is served at its pack's address,** `/api/packs/{fingerprint}/art/{name}`, and never changes there. The answer says what kind of file it is, and that nothing in it may run or load anything else.
  The app shows it only as an image, where browsers don't run an SVG's scripts.
- **They're kept with the pack and go with it,** when it's taken down or nothing has used it for long enough.
- **They're on the role sheet and the tokens to print.** A picture that can't be fetched leaves no gap: the words say everything it does.

## Consequences

- [ADR 0099](0099-storing-packs.md) expected each picture to be kept once under its own fingerprint. Two versions of a pack now each keep their own copy. A pack holds 8 MB at most, and in return deleting one needs no count of
  who else uses its pictures.
- Pictures aren't kept for use offline. A sheet opened offline has its words.
- The packs that come with the app have no pictures. If one ever does, they'll have to come with the app too.

## Alternatives considered

- **Showing a space's pictures as well,** with reports to catch the bad ones. Someone would have to see one first, and there may be children among them.
- **Turning each SVG into a flat image.** That removes any script for good, but adds a drawing library to the server for something browsers already refuse to run.
