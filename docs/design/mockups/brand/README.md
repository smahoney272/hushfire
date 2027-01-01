# Hushfire

**A warm room after dark: one fire, a circle of chairs, and a little paper theatre for the moments that matter.**

Hushfire is an open-source platform for social deduction games, played online or around a real table. This brand book covers the default Hushfire look, the flagship instance's identity, and the rules every whitelabelled instance keeps. Two ideas drive it:

1. **Hearthlight** is the everyday room. Warm light pools in the middle of the circle, and everything you can't see sits in the dark beyond it. Day and night are literally the two themes.
2. **Paper Theatre** stages the big moments. Cut-paper layers, silhouettes and a single spotlight turn a vote, a death or the final reveal into a scene.

The room is for play; the theatre is for drama. Most screens are Hearthlight only. Theatre appears when the game wants everyone to hold their breath.

## Principles

- **Light is the narrator.** Where the light falls tells you what matters: the active seat glows, the nominee stands in the spotlight, the dead step out of it. Light is never the only signal, though: every lit state also has a shape and a word.
- **Warm, not spooky.** Firelight, linen, ember and smoke violet. Avoid wolves, blood, gothic moons and Halloween orange-on-black. Games bring their own flavour; the platform stays a welcoming room.
- **Paper you could hold.** Panels are flat cut paper with hard one-step shadows (`shadow-paper`), never glassy blur. Edges are clean on anything you read and deckled only on decoration.
- **Theatre on cue.** A staged moment happens once, is skippable, and can be calmed or turned off. Normal UI never animates for its own sake.
- **Anyone can play.** Accessibility (ADR 0005) is part of the brand: contrast that passes in both themes, nothing told by colour alone, everything playable by keyboard and screen reader.

## Voice and tone

Hushfire talks like a good host at game night: warm, a little wry, and always clear about what just happened. The game is the drama; the interface is the friend who keeps track.

| Moment | Say | Not |
| --- | --- | --- |
| Joining a listing | "Pull up a chair" | "Submit application" |
| Night falls | "Night falls. Close your eyes, Sam." | "Phase transition: NIGHT_1" |
| A death | "Jules died in the night." | "Jules was brutally slain!" |
| Vote prompt | "Theo is on the block. Add your spark?" | "Cast vote (Y/N)" |
| Error | "We lost the table for a moment. Reconnecting…" | "Error 503" |
| Leaving | "Leave the circle? The Narrator will fill your seat." | "Are you sure?" |

- **Plain first, flavour second.** Facts come before atmosphere: who, what, what you can do now. Screen readers hear the same sentence.
- **Sentence case** everywhere, buttons included. Uppercase only for short `label` eyebrows like "DAY 2 · DUSK".
- **Never cruel, never gory.** Players are friends lying to each other for fun. Copy never mocks a player for losing, being new, or being slow.
- **Name the game's words.** Each game pack supplies its own terms (town, village, loyalists). The platform's own copy stays neutral: "the circle", "the block", "the Narrator".
- **Inclusive by default.** Use "they" for players unless they set pronouns. Age-gated and minors' spaces use the same voice, minus anything that encourages contact with strangers.

## Colour

Two themes from one token set: **Night** (the default, soot and ember) and **Day** (linen and ember-brown). Users can follow their system setting or choose; a high-contrast variant is planned (ADR 0005).

**The core five:** `bg` (soot / linen), `surface` (paper), `text` (cream / ink), `ember` (the accent), `smoke` (violet, the night's second colour). Theatre adds `lantern` (spotlight amber), `silhouette` and `curtain`.

Rules:

- Text uses `text`, `text-muted`, `ember`, `smoke`, `lantern` or a faction colour, on `bg`, `surface` or `surface-raised`. Every one of those pairs is at least 4.5:1 in both themes, and body text is 12:1 or more.
- `ember` is the text-safe accent; `ember-fill` is for big fills (buttons, the fire, sparks) with `on-ember` text. In Day, a filled ember control also gets a `text`-coloured border, because the fill is under 3:1 against linen.
- Use ember sparingly: one primary action per view, the live phase label, the active seat. If everything glows, nothing does.
- `glow`, `spotlight` and `curtain` are atmosphere. They never carry text and never act as the only state signal.
- **Factions** (`faction-town`, `faction-shadow`, `faction-wild`) always come with their glyph and name. Town is the lighter of the two in both themes, so they differ in lightness as well as hue, and they're blue against red, which most colour-blind players can still tell apart.
- At night, a `silhouette` figure gets a 2px `line-strong` rim, or it disappears into the soot.

## Typography

| Role | Family | Why |
| --- | --- | --- |
| Display | **Fraunces** (variable; SOFT 100, italic for moments) | Warm, slightly wonky old-style serif: storybook without being twee. |
| Text and UI | **Atkinson Hyperlegible Next** | Designed for low-vision readers; clearly different letterforms (I, l, 1) matter when names are your evidence. |
| Numerals | **JetBrains Mono** | Tabular figures so timers and tallies don't jitter. |

All three are SIL Open Font License fonts on Google Fonts, so instances can self-host them. Load Fraunces with the `opsz` and `SOFT` axes and set `font-variation-settings: "SOFT" 100` on display text.

- One `moment` line per screen at most; `title` for the screen or phase headline; `heading` for game and role names.
- Italic display is for the voice of the game (phase headlines, moments). Roman display is for names and labels.
- Body text never goes below 16px for anything a player must read to act; `small` (14px) is for secondary details only.
- Instances may swap the display face (it's a theme setting). Atkinson Hyperlegible Next stays the default UI face, and the user's readable-font setting always wins.

## The mark

The Hushfire mark is a **flame with a crescent moon cut out of it**: the fire you gather around, and the night you keep secrets in. It's one solid shape, so it works in a single ink and at favicon size.

- **Night:** `hushfire-mark-night.svg` (ember `#FF9A57`) on soot or any dark ground.
- **Day:** `hushfire-mark-day.svg` (`ember-mark` `#C94F17`) on linen or any light ground.
- **One ink:** `hushfire-mark-soot.svg` and `hushfire-mark-cream.svg` for print, embossing and photos.
- **App icon:** `hushfire-app-icon.svg` (rounded) and `hushfire-app-icon-maskable.svg` (full-bleed, mark in the safe zone) for the PWA.
- **Wordmark:** "Hushfire" in Fraunces 600, SOFT 100, roman, set to the mark's height, with half the mark's width as the gap. Outlined wordmark files are still to be made; until then, typeset it. The Logo component shows the lockups.
- **Clear space:** half the mark's width on every side. **Minimum size:** 16px for the mark, 96px wide for the lockup.
- **Don't:** recolour outside the four inks, add glows or gradients, outline it, rotate it, put it on busy photography without a solid plate, or fill the crescent in.

## Iconography

- Inline SVG on a 24px grid, 1.75px rounded strokes, `currentColor`. Filled shapes only for state glyphs.
- **Faction glyphs:** town is a sun disc, shadow is a crescent, wild is a spiral. They match the faction colours but always stand alone too.
- **State glyphs:** on the block is an upward triangle; a vote is a diamond spark; dead is a dashed outline with a cross; speaking is three short sound arcs; whispering is a speech bubble with an ellipsis.
- No emoji in the UI. Players can use them in chat.
- Every icon-only button has an accessible name; every decorative icon is `aria-hidden`.

## Materials and layout

- **The circle** is the heart of the table screen: seats on a ring around a central fire, with a list view equivalent for screen readers and small phones.
- **Paper layers:** `bg` is the room, `surface` is the first sheet, `surface-raised` the second. Each layer up gets one `shadow-paper` step. Three layers at most.
- **Shapes:** things around the fire are round (`radius-round`: seats, sparks, buttons). Things you hold are paper (`radius-paper`: role cards, tickets, Narrator sheets). Directory invites are soft cards (`radius-card`).
- **Texture:** a faint linen grain and a radial vignette may sit on `bg` only, never behind text blocks or inside controls.
- **Spacing:** the `space-*` scale, on a 4px base. Generous around the circle; dense lists use `space-3`.

## Staged moments

Every moment has three motion levels, chosen by the user and defaulting to their system setting: **Full**, **Calm** (crossfades only, under 300ms) and **Off** (instant). Each also has a screen-reader line, announced through the live region, and a short sound with a caption. Every moment is skippable, and nothing important happens only during the animation.

| Moment | Full | Screen reader |
| --- | --- | --- |
| **Night falls** | The light pulls in from the edges to an ember at the centre; the theme crossfades to Night; seats become paper silhouettes, and only players with a night action stay lit. | "Night 2 falls. You have a night action." |
| **On the block** | The nominee's seat steps downstage into a `lantern` spotlight cone, with an ember ring and `shadow-glow`. | "Mara nominates Theo. Theo is on the block." |
| **Voting** | Each vote is a spark that flies to the nominee's fire; the tally prints beside it in `count`. | "Rowan votes yes. 4 of 5 needed." |
| **A death** | The seat's flame curls into smoke; the token turns face-down and its outline goes dashed. | "Jules died in the night." |
| **Role reveal** | A paper card lit from behind; hold to turn it over. | "Your role: Lamplighter. Town." |
| **Game end** | The curtain rises; dawn floods the room; each silhouette turns to show its role, in seat order. | "The town wins. Roles revealed: …" |

## Whitelabelling

Instances own their brand (ADR 0004). This is the line between what an operator changes and what every instance keeps.

**Operators change:** instance name and logo, `ember` / `ember-fill` / `on-ember` / `ember-mark` (their accent), `smoke`, the display face, the default theme, copy tone within the voice rules, legal links, and which games are enabled.

**Every instance keeps:** the layout and seat circle, faction glyphs, state glyphs, the staged-moment structure and motion levels, the type scale, the accessibility rules, and the token names.

- Instance colours are validated when saved: an accent that fails 4.5:1 as text, or 3:1 as a fill against its background, is rejected with a passing shade suggested.
- **Powered by Hushfire** is optional. If shown, it's a single `small` line with the mark at 16px, in the footer or the About screen.
- An instance must not use the Hushfire mark or name as its own identity (see `TRADEMARKS.md` in the repo).

## Accessibility at a glance

From ADR 0005: WCAG 2.2 AA plus selected AAA. In brand terms that means body text at 7:1 or more, focus rings 3px in `focus` with a 3px offset, targets at least 44px, no state by colour alone, three motion levels, captions for every sound, and every theme checked by CI.
