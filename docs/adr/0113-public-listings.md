# 0113. Public listings are a space's invitations

- Status: Accepted
- Date: 2026-12-29

## Context

[community.md section 3](../design/community.md#3-the-directory) describes the directory: where people find games in spaces they aren't in. Until now
every way into a game was a link or a membership, so everyone in a room knew somebody there. A listing brings strangers together, which is
when most of the protections in [safety.md](../design/safety.md) begin to matter.

The design says what a listing shows. It leaves open who can make one, who can see it, and what happens to it afterwards.

## Decision

- **The directory is off until the operator turns it on,** with `[rooms] online = "public"`. That allows everything `"invite_only"` does, and listings too.
- **A listing belongs to a space or a group,** and whoever can run games there can make one. Personal spaces can't have them: a public game needs somewhere with
  people who look after it.
- **A space lists none until someone who can change its settings says it may.** Spaces are private, and a listing shows its name to strangers, which isn't for each of its
  Narrators to decide. Turning it off takes every listing down. A listing in a group that's joined by link names only the space, since nobody outside knows the group is there.
- **Its audience is its place's.** Nobody chooses it, so it can't differ from who the game lets in.
- **Seeing the directory takes an account.** Without one we don't know someone's age, and can't leave out games that aren't for them or people they've blocked.
- **Someone is shown only listings they could join:** the audience takes their age, neither they nor whoever runs it has blocked the other, and they
  aren't banned from the place. A listing left out isn't mentioned, and asking for it by its id gets the same answer as one that doesn't exist.
- **Someone under 18 can't make one,** unless the instance allows suggesting minors to others, which is off by default. A listing puts whoever runs the game in front of
  strangers, and minors aren't discoverable. They can still run games for their own space.
- **A new account can't make one** until it's as old as the instance asks before talking in a listed game: 24 hours, unless it's changed. The design would count games
  played, and can once history is kept (`POL2`).
- **An account can have 10 listings waiting to start,** and one can be made up to 90 days ahead.
- **Its title and description pass the name filter,** and aren't links. They're the first words a stranger reads.
- **A game in person is listed only in an adults-only space,** on every instance. It names an area and never an address, and an area with a number in it is refused.
- **Teens-only spaces have them too,** and only teenagers and those who help run the space are shown them ([ADR 0149](0149-teens-only-listings.md)).
- **It's deleted a day after it starts,** and with its place, or with the account that made it. The database keeps no history of who listed what.

## Consequences

- An instance that's `"invite_only"` is exactly as it was.
- Search engines and visitors can't see the directory. An operator can offer [a public feed](0150-public-feed-of-listings.md), which says less.
- A report about a listing needs its words, since the listing will soon be gone. The report keeps them, as it does a message's.
- A listing a moderator hides stays in the database until it would have been deleted anyway, so that undoing it shows it again.
- Someone who's 17 and narrates well can't be found by strangers. An instance for schools or clubs can choose otherwise.

## Alternatives considered

- **Showing it to everyone, with the age asked first.** A visitor could say anything, and again on each visit. An account's age can't be raised without a check.
- **A listing for each room.** A game listed for next week has no room yet, and rooms are deleted after some days.
- **Letting anyone in a space list a game.** Whoever answers for a space chooses who runs its games, and a public one is seen under the space's name.
