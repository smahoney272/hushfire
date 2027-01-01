# 0140. A template is a listing without its start, kept for oneself or shared in a space

- Status: Accepted
- Date: 2026-12-30

## Context

[community.md section 8](../design/community.md#8-creator-tools) wants a whole game's setup saved for reuse: listing text, role list, settings, rooms, video and channel choices, and joining rules.
They can be shared in a space, or published beside packs.
Someone who runs games already keeps the setup itself, with its role list and rule changes ([ADR 0103](0103-keeping-setups.md)).
A listed game's room opens with the game as it comes, and nothing about its channels can be chosen in a listing yet ([ADR 0116](0116-joining-a-listed-game.md)).

## Decision

- **A template is everything a listing says, and how often it repeats.** That's its words, game, length, seats, joining rules, questions and how people talk. It has no start and no address.
- **Someone keeps one from the form they list games with,** and fills the form in from it the next time. Nothing's listed until they've said when it starts and sent it.
- **It's for them alone, or for everyone who runs games in a space and its groups.** Other members aren't shown them.
- **It has to be something they could list there when they keep it,** and its words are checked the same way. The listing made from it is checked again.
- **Keeping one with a name they've used replaces it.** Two people can share one by the same name, since each says whose it is.
- **Whoever kept it can delete it.** A moderator of the space can take out a shared one, and the audit log says so.
- **Someone can keep 20, and a space can share 50.**

## Consequences

- Changing a template changes no listing made from it, and nothing is said about which listings were.
- Shared ones go when the account of whoever shared them is deleted, as listings do. A kept setup stays, because it has no words in it but its name.
- A game's role list is chosen in its room, from a kept setup if they like, and not from the listing.
- There's no button to report a shared one. Moderators of the space can take it out, and only people who run games there see it.
- Publishing them for everyone is in [ADR 0144](0144-publishing-templates.md).

## Alternatives considered

- **Copying a past listing.** Listings are deleted a day after they're played, and there'd be nothing to share.
- **Putting the kept setup inside the template.** The room can't open with one yet. When it can, a listing will name it, and so will a template made from that listing.
- **Keeping the address too.** A regular venue would save typing. Someone's home would be kept, and shared, long after a game.
