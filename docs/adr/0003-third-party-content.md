# 0003. Game content and third-party IP

- Status: Accepted
- Date: 2026-12-16

## Context

Communities built around proprietary games depend on their owners' licensing decisions. Fan-content
permissions can be revocable, and many creators now want alternatives they control. Hushfire must
be able to run those _styles_ of game without touching protected expression: names, ability text,
art, lore and trademarks. Some game systems may be openly licensed, or their rights holders may
grant permission, and we want to be able to include those.

## Decision

- The engine implements **mechanics generically**. Content supplies names, words and art.
- **Official content is original** (clean-room) and licensed CC BY 4.0.
- **Third-party content is allowed** when its license permits redistribution and commercial use
  (or a maintainer approves written permission), its provenance is recorded in the pack's
  `SOURCE.md`, and its license is declared to REUSE. NC/ND-licensed and unlicensed content stays
  out of the repository.
- Instance operators may load packs that aren't in this repository, at their own
  responsibility. The platform will provide licensing metadata on packs, plus reporting and
  takedown tooling.
- Full rules: [CONTENT_POLICY.md](../../CONTENT_POLICY.md). AI tools are bound by the same rules
  ([AI_POLICY.md](../../AI_POLICY.md)).

## Consequences

- `reuse lint` in CI makes it impossible to merge content without a declared license.
- The content-pack format needs metadata fields for license, author and source. This feeds the
  design doc.
- Instance moderation tooling (reports, takedowns) becomes a platform requirement.

## Alternatives considered

- **A blanket ban on third-party content.** Simpler, but it would exclude openly licensed
  systems that creators may publish as alternatives.
- **Allowing anything and relying on takedowns.** This puts the project at legal risk and
  undermines trust.
