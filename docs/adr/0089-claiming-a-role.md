# 0089. Claiming a role in a room's chat

- Status: Accepted
- Date: 2026-12-27

## Context

[Table section 3](../design/table.md#3-text-channels) wants a "Claim a role" helper, which posts a formatted claim and fills in
everyone's claims tracker. Saying you're a role is the most common move there is, and a claim buried in a sentence is easy to
miss. The Narrator can already record a claim said aloud as part of the game ([ADR 0020](0020-abilities-in-packs.md)), which abilities can read.

## Decision

- **A claim is part of a message:** the role, by its identifier in the game's pack, with or without words. Each reader sees
  the role's name in their own language, and it stands out from the words.
- **It goes to whoever can read the message, and nobody else.** Someone can claim one thing to the werewolves and another in the square.
- **Only a player can claim, and only a role the game could have:** those on its role sheet, which everyone can read. The list is the
  same for every player, so it says nothing about what was dealt.
- **The server never says whether a claim is true,** to anyone, and the form says it doesn't have to be.
- **It isn't an event in the game.** No ability can read it. What a player says in chat can't change the rules' state unless the
  Narrator records it.
- **It can't be changed, only taken down.** Changing the words leaves it as it is.
- **A report keeps it,** taken down or not, and it's in the copy of someone's data.

## Consequences

- The claims tracker (`TBL2`) can be filled in on each player's own device from the claims they were sent, so it can't show one they weren't.
- In a channel where messages have no names, neither do claims, except for the Narrator.

## Alternatives considered

- **Posting ordinary words,** such as "I'm the Seer". They couldn't be told from a joke or a quote, or read in another language.
- **Recording each claim in the game.** A message only some can read would become something every ability can see, and an
  ability that acts on claims would run on whatever anyone types.
