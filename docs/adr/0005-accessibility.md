# 0005. Accessibility is a release requirement

- Status: Accepted
- Date: 2026-12-16
- Amended: 2026-12-17 (the Narrator also grants extra time)

## Context

Social deduction is a game of conversation, timing and hidden information. Each of those can
shut people out: voice-only discussion, tight timers, colour-coded teams, dense visual state such
as a circle of seats, and fast phase changes. Hushfire should be a place anyone can play, and
whitelabelled instances must not be able to break that.

## Decision

**Standard.** WCAG 2.2 Level AA is the minimum for every screen and flow. We also adopt these
Level AAA criteria, because they matter most in this genre:

- 1.4.6 enhanced contrast: body text aims for 7:1, and nothing falls below 4.5:1.
- 2.2.3 and 2.2.6: timing that can be adjusted.
- 2.3.3: animations triggered by interaction can be turned off.
- 2.4.13: focus appearance.
- 2.5.5: target size of at least 44 × 44 px.

**Themes.** Dark, light and high-contrast themes are built from one token set. Themes follow the
user's `prefers-color-scheme`, `prefers-contrast` and `prefers-reduced-motion` settings, and the
user can override each one.

**Never colour alone.** Teams, alignment, alive or dead, speaking, nominations and vote states
always carry a shape, icon, pattern or text label as well as colour. Palettes are checked against
protanopia, deuteranopia and tritanopia simulations.

**Screen readers and keyboard.**

- A whole game can be played with the keyboard alone, and with NVDA, JAWS, VoiceOver and
  TalkBack.
- Built on semantic HTML first, with ARIA only where HTML falls short.
- Game events (phase changes, deaths, votes, whispers addressed to you) are announced through a
  live-region announcer that the user can make more or less verbose.
- The seat circle has an equivalent list view.

**Time.** Timers are a core mechanic, so:

- warnings come before automatic actions;
- the Narrator or host can grant extra time per player as an accommodation;
- the user can choose how a countdown is announced;
- nothing important happens only during a brief animation.

**Voice and sound.**

- Every voice channel has a text equivalent.
- Live captions are an opt-in, made on each speaker's own device ([ADR 0169](0169-live-captions.md)).
- Every sound cue has a visual equivalent, and the reverse.

**Text and layout.** Text can be enlarged to 200%, and layouts reflow down to 320 CSS px wide.
Users can choose a more readable font and wider spacing.

**Whitelabelling.** Instance themes are validated against these rules when they're saved. An
accent that fails the contrast rules is rejected, with a suggested shade that passes.

**Testing.**

- `axe-core` checks run in Playwright for every screen.
- Contrast checks on the design tokens run in CI, and also on instance themes.
- Snapshots simulate colour-vision deficiencies for key screens.
- Before each release, someone tests manually with a screen reader and with only a keyboard, and
  the checklist is kept in `docs/`.

## Consequences

- Visual directions are judged against these rules before they're adopted. Expressive design is
  welcome, but motion needs reduced-motion fallbacks and texture must not reduce legibility.
- Game-definition data needs text labels and descriptions for everything shown visually, such as
  role icons and team markers.
- A screen that fails accessibility checks isn't done, just as a screen without tests isn't.

## Alternatives considered

- **AA only.** This is the legal baseline in many places, but leaves out timing, motion and
  target-size needs that are central to this genre.
- **Full AAA.** Some AAA criteria (such as sign language for all media) aren't practical for
  live, user-generated play. We adopt AAA where it fits the genre instead.
