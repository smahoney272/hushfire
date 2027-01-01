# 0101. Exact rules text is a tree of templates that the app words

- Status: Accepted
- Date: 2026-12-28

## Context

[Game-model section 9](../design/game-model.md#9-rules-text) asks for rules text generated from each ability's own parts, so that it
always matches what the ability does. It says the templates are Fluent, as packs' words are. The app's own words are in i18next, with
their own types, tests and translation. Packs' authors never see the templates, and each language needs them only once.

## Decision

- **The pack crate says an ability as a tree, in no language.** `hushfire-games` turns each part into a template's key and what goes in
  its gaps: names from the pack, numbers, letters, lists and more templates. Every match is exhaustive, so a new part of the ability
  language doesn't compile until it can be said.
- **The app has the templates, with the rest of its words.** A test reads the keys and gaps from the Rust and fails if a sentence is
  missing, unused or leaves something out.
- **It's made from the finished ability,** after presets are filled in, so there's nothing for a pack to write or keep up to date.
- **Whoever holds the ability is "you".** Each thing chosen or worked out gets a letter, A and then B, so a later step is clear about
  which it means. Where "and" and "or" could be read two ways, there are brackets.
- **Information says how far it can be trusted,** in the glossary's words: "must be false", "might be false".
- **Names the pack doesn't word are shown as they're written,** with spaces for hyphens.
- **It's on the role sheet, closed until it's opened,** under each role and each rule the setup shows. A role with no card text has it
  open. The sheet is the same for everyone and never says which roles are in play, and neither does this.

- **It's on every card a player or the Narrator reads in a game too,** below the card text. It's worked out on that device when it's
  opened, and what's fetched for it is the same whatever the role is, so a request never gives a role away.
- **What its special words mean is listed under the rules,** a tap away, for just the words those rules use. They're found by which
  sentences were used, so it works in every language. A link on each word would put many more stops in the way of anyone using a
  keyboard or a screen reader.
- **The compiler warns about card text in English** where it can be sure: it says information "might be" false when its ability never
  tells it that way, or leaves out how many players to choose or how many times something can be used. Other uses of "might" are only
  English, and aren't checked. Bigger numbers than ten aren't either.

## Consequences

- Every pack has complete rules in any language the app is translated into, including packs added by spaces.
- It's precise rather than pretty. Long abilities take some reading, which is why card text comes first.
- Languages that change words by case or gender will find some gaps hard to fill well. The first translation will show how much that matters.
- The engine's download grows by about 85 KB before compression.

## Alternatives considered

- **Fluent templates in the pack crate,** as the design first said. That's a second set of translations of the app's own words, and more for
  every device to download inside the engine.
- **Sentences made in Rust.** They'd be in English only.
- **Asking authors to write it.** It could then be wrong, which is what exact text is for avoiding.
