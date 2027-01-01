# 0048. Names are checked by whole words, with our own checker

- Status: Accepted
- Date: 2026-12-23

## Context

[Overview decision 8](../design/README.md) asks for name safety without false positives: whole words,
matched after undoing lookalike letters and similar tricks; three outcomes; names people use for
themselves allowed; nobody passing for a moderator or the Narrator; lists for each language that an
instance can change, and stricter for minors; and forced renames with a reason and an appeal.

`rustrict` was the candidate library. It's made for chat in English. It has one list for the whole
program, which can only be added to through a function it marks as unsafe, so two languages or an
instance's own words can't be told apart. It looks for words inside other text and relies on a list of
exceptions, which is what blocks people whose surnames hold a rude word. Where its list comes from
isn't stated either, and we have to be able to say that of our content.

## Decision

- **The checker is ours,** in `names/` in the server. It undoes lookalike letters, digits standing for
  letters, repeated letters and separators, and then compares whole words. "Scunthorpe" and "Dickens"
  pass, because nothing looks inside a word. It needs no new dependency.
- **Each list has words that are blocked, words that are flagged, and swearing,** which only the
  strict rules block. Lists are kept short. Words people use for themselves are never on them, and a
  test says so. English is the only list so far.
- **The strict rules are a safety setting,** `names`, on in the preset for minors and always in rooms
  for teens only ([ADR 0029](0029-one-policy-engine.md)).
- **An instance adds or takes away words** under `[names]` in its file. They're never sent to a
  browser.
- **A name is checked on the way into a room,** with the pronouns. Someone whose name is blocked is
  told which of the two it is and can ask for a review, without an account. Someone whose name is
  flagged comes in, and isn't told. It becomes a case for the team.
- **What a moderator allows is that whole name, for anyone on the instance,** and comes before every
  list. The word stays blocked elsewhere.
- **Only whoever runs a game can have "Narrator" in their name,** and nobody can have a name that
  reads like the Narrator's own.
- **A forced rename takes the name at once.** Until the person chooses another, they go by their number
  in the room, such as "#3". A number can't be chosen as a name. The game goes on meanwhile.
  An account loses the name in every room, and can't use it again while the decision stands. Undoing
  the decision gives it back to anyone who hasn't chosen another.
- **There's no other way to change a name in a room,** so names stay fixed while people are seated.
- **Packs' text uses the same checks,** through `Names::text`. Packs can't be uploaded yet, so for now
  a test checks the ones we ship. Whatever adds uploads calls it.

## Consequences

- Splitting a word into pieces ("wo lf") or starring a letter out gets past the check. Joining the
  pieces would block innocent names, so those are left for reports.
- A guest told to change a name can take it again in another room, because nothing says they're the
  same person. If the name itself is the problem, an operator adds its word to the list.
- The board of an in-person game checks nobody's name: it works offline, and everyone there can see
  each other. Phones that join one through the server are checked.
- Names already in a room aren't checked again when a list changes.
- A language without a list has only the instance's own words, and the others' lists. Adding one needs
  someone who speaks it.
- Moderators can see the names an account has had since profiles gave accounts names
  ([ADR 0059](0059-profiles.md)).

## Alternatives considered

- **`rustrict`,** for the reasons above.
- **A hosted moderation service.** It would send every name to a third party, and a self-hosted
  instance would need an account with it.
- **Taking the person out of the room until they choose a name.** It would spoil the game for everyone
  else, over a name that's already hidden.
- **A placeholder such as "Player 3".** It needs translating, and someone could be called that.
