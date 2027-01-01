# @hushfire/ui

The Hearthlight design tokens and the components every Hushfire client shares. The brand book is
in [docs/design/mockups/brand](../../docs/design/mockups/brand/README.md).

- `tokens.ts`: the Night and Day themes, kept in step with the brand pack's `tokens.json` by a
  test, plus the tokens an instance may override.
- `contrast.ts`: the contrast rules from ADR 0005, checked on the tokens in CI and on every
  instance theme at build time.
- `Seat`, `Button`, `Mark`, `FactionGlyph`, `StateGlyph` and the live-region `AnnouncerProvider`.
- `PromptControl`: the general version of the four kinds of prompt in the
  [screen format](../../docs/design/screen-format.md), so any mechanic is playable.
- `styles.css`: type styles, paper, motion levels and component styles.
- `@hushfire/ui/testing`: `axeViolations` and `accessibleName` for tests.
