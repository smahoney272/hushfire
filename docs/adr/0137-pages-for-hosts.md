# 0137. Whoever runs a listed game has a page in that space, reached from the game

- Status: Accepted
- Date: 2026-12-30

## Context

[community.md section 8](../design/community.md#8-creator-tools) gives people who run games a profile: a bio, what they run, upcoming games, kudos, and links to streams or donation pages.
People have a different name in each space, and nothing connects those names ([ADR 0133](0133-follows.md)).
What someone is thanked for already shows on their listings, rounded ([ADR 0128](0128-kudos.md)).
Links are off by default where people under 18 can be ([safety.md section 7](../design/safety.md#7-minors)).

## Decision

- **One page for each space they run games in.** It has the name they use there, what they wrote for that space, and the games they list there. It never says that they run games anywhere else.
- **It's reached from a listed game, and shown to whoever is shown that game.** It has no address of its own. Someone they've blocked, or who is the wrong age, finds nothing, as with the game.
- **They write up to 500 characters and up to three links.** Both are optional, and the page is there without them. Their words are checked as a listing's are.
- **A link has to be a whole `https` address.** Where people under 18 can be, it can only be followed if the chat rules there would let it be. Otherwise it's plain text.
- **The page says that links go to other sites nobody has checked.** The app takes no money and has no part in what someone asks for elsewhere.
- **A report about the game keeps the page too,** and goes to the same queue. A moderator can hide what the person wrote without hiding their games. It's shown again if that's undone, or once they write something else.
- **What they wrote goes when they leave the space.** It's in their download.

## Consequences

- Someone who runs games in two spaces writes about themselves twice.
- Between their games there's no page to find. Whoever follows them hears of the next one.
- The systems and setups they run aren't a list of their own. Their games show them, and they can say so.
- Someone whose words were hidden can write the same thing in other words at once. A moderator can hide that too, or do more.
- A link's address can still be read and typed in where it can't be followed.

## Alternatives considered

- **One profile for the whole instance.** It's written once, and it would connect names someone keeps apart.
- **A page anyone can be sent.** It would suit someone's stream, and it would be public writing that no game's audience limits.
- **No links where people under 18 can be.** It's stricter than chat, and people would write the address among their words.
- **Having moderators look at each page before it's shown.** Small spaces would keep people waiting, and listings aren't looked at first either.
