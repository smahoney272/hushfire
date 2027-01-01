# 0148. A listed game can say what it costs, and is paid for somewhere else

- Status: Accepted
- Date: 2026-12-30

## Context

Decision 9 of the [overview](../design/README.md#decisions-so-far) keeps payments out of the app. A listing can be marked paid and link to its creator's own page, and spaces for
minors can hide those. Links are already plain text where people under 18 can be, unless the safety settings or the instance's list of sites allow them
([safety.md section 7](../design/safety.md#7-minors)).

## Decision

- **A listing can say how much, in its host's own words, and where to pay.** The page has to be a whole `https://` address, and it's always shown in full. Nothing here takes
  money, knows who's paid or counts it.
- **The price is said wherever the game is:** in the directory, on its page above the chairs, and in the filters. The page says that the instance doesn't handle the money.
- **A new safety setting, `minor_paid`, says whether they can be listed where people under 18 can join.** It's allowed by default and off in the strict preset, and a space or
  group can turn it off for itself but not back on. Turning it off hides those already listed. Places for adults only aren't affected.
- **The address follows the rules for links.** Someone under 18, or anyone in a space they can join, is told the price and shown the address as plain text.
- **Only an adult can charge.**
- **The price can't go up, down or appear once someone has a chair.** The game can become free, and the page's address can be put right.
- **A game whose pack is under a licence against commercial use can't cost anything.** That includes what it was adapted from. A licence that isn't on the SPDX list counts as
  one of those, since the server can't tell what it says.
- **A template published for everyone leaves the cost out,** as it does the area.

## Consequences

- Someone can take a chair and not pay, or pay and find no chair. That's between them and the host. The page says that a chair isn't a ticket.
- A price is text, so games can't be ordered or filtered by how much. Ticketing in the later pipeline would add an amount and a currency.
- A misleading price or page is a matter for reports, like anything else in a listing.

## Alternatives considered

- **An amount and a currency.** Better for searching, but it can't say "pay what you can" or "£4, or free if you're new", and nothing here adds up money.
- **Off by default where people under 18 can join.** Safer still, but the design settled that those spaces can hide them, and under-18s get no link to follow.
- **Asking whether someone has paid.** It would make the host's record of payments ours to keep.
