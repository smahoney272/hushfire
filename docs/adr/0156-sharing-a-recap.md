# 0156. A Narrator's note on a game, and sharing a recap by its link

- Status: Accepted
- Date: 2026-12-30

## Context

[community.md section 6](../design/community.md#6-history-and-stats) gives a recap the Narrator's optional notes, and lets a space make its recaps public. [ADR 0152](0152-recaps.md) left both out: notes are words
that people wrote, and a public page is read by anyone.

## Decision

### Notes

- **Whoever ran a game can write one note about it,** of up to 1,000 characters, on its recap. They can change it or take it out.
- **Whoever can look back on the game sees it,** and nobody else. Someone with a block between them and its writer doesn't.
- **Its words are checked as they would be where under-18s are,** since who can look back can change later.
- **It's reported to the instance's team,** which can hide it and undo that, as with [a published template](0144-publishing-templates.md). A hidden one can't be written again.
- **It goes with the recap:** after 90 days where anyone under 18 could be, and when its writer leaves the game, stops keeping their games or deletes their account.
- **What a Narrator noted during the game stays on their device** ([ADR 0097](0097-notes-stay-on-the-device.md)). This is written afterwards, to be read.

### Sharing by link

- **A space can let its games be shared with anyone who has a link.** It's a fourth answer to who can look back, after nobody, the players and every member. It isn't where a space starts.
- **Players are told in the lobby first,** and only games played since can be shared, as with members.
- **Whoever was in a game can make its link, and any of them can turn it off.** A new one has a new address.
- **The page names nobody and has nothing anyone wrote.** Every player is a seat number, even to someone who knows them, and the Narrator's note isn't there. So there's nothing on it for a stranger to report.
- **It says the same as the recap otherwise,** and can be stepped through.
- **Only games whose words everyone here is offered.** A pack a space added for itself has words that nobody checked for
  strangers, so its games can't be shared. Nor can one whose pack has since been taken out or updated.
- **Search engines are asked to leave it out,** and one connection can open only so many an hour.
- **It stops when the recap goes,** or the space changes its mind. Turning it back on makes the same links work.

## Consequences

- Whoever has a link can pass it on, and nothing stops them saying who sat where.
- A streamer who wants names beside a public recap adds them where they post it.
- The instance's team can read a note only from a report of it.

## Alternatives considered

- **Letting each player choose to be named on the public page.** Then not being named says something too, and one player can work out the rest for everyone.
- **Showing the note on the public page.** It's where a Narrator would name people.
- **An address anyone can guess, or a list of public games.** People who share a game choose who with.
