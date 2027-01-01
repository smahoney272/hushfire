# 0004. Whitelabel instances from day one

- Status: Accepted
- Date: 2026-12-16

## Context

Communities, clubs and creators want to run their own branded social deduction sites without
maintaining a fork. Retrofitting branding into an app that hard-codes it is expensive, so this
has to be a foundation.

## Decision

Everything that identifies an instance to its users is **instance configuration**, resolved at
runtime (or, for the offline PWA, at install or build time from the instance it came from):

- **Identity:** name, short name, description, logo, favicon and PWA icons, social preview image.
- **Theme:** design tokens (colors, typography, radii) applied as CSS custom properties. Light
  and dark variants are required.
- **URLs and contact:** domain, support contact, links to terms, privacy policy and community
  rules.
- **Source link:** the "Source code" URL (AGPL §13), pointing to the code the instance actually
  runs.
- **Attribution:** "Powered by Hushfire", on by default and switchable off.
- **Content and features:** enabled game systems and content packs, default locale, feature
  flags.
- **Providers:** sign-in providers, voice and video providers (LiveKit, Discord, none), email
  sender.

Rules for code:

- User-facing strings go through i18n, and the instance name is a variable, never a literal.
  "Hushfire" appears in code identifiers, docs and the attribution only. A CI check for the
  literal in user-facing client code will be added with `apps/web`.
- The PWA manifest, emails and social metadata are generated per instance.
- Configuration has a typed, versioned schema with validation and migration, like game
  definitions.

## Consequences

- Every UI feature has to be built against theme tokens and the i18n layer from the start.
- Instance configuration becomes a public, versioned format, which needs docs and tests.
- **Open question for the design doc: the tenancy model.** Options are one deployment per brand
  (simple self-hosting), one deployment serving many branded communities (cheap hosting for
  small groups), or a cross-instance directory or federation, so that public game search isn't
  split across instances. These aren't mutually exclusive. The data model should leave room for
  multiple tenants even if version 1 ships single-tenant.

## Alternatives considered

- **Branding by forking.** Every operator would carry merge conflicts forever, and AGPL
  obligations would apply to purely cosmetic changes.
- **Build-time-only theming.** Simpler, but every rebrand would need a rebuild, and one
  deployment couldn't serve several communities.
