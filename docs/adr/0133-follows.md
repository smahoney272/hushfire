# 0133. Someone is followed in one space, and never told

- Status: Accepted
- Date: 2026-12-30

## Context

[community.md section 7](../design/community.md#7-social) has one-way follows for Narrators and spaces, so a player hears of new games without a friendship.
People can go by another name in each space, and a listing gives no ids of people, so that nobody can tell that two names are one person.

## Decision

- **A follow starts at a listed game,** from its page: all the games its space lists, or those its host lists in that space. So only someone who may see a game can follow from it, and there's no list of people to pick from.
- **Following someone is for one space.** Their games in another aren't in the follower's news, because that would tie the two names together.
- **Nobody's told that they're followed,** or by how many. Their own download doesn't say either. The follower's download names the space, and not the person.
- **New games are in the follower's news,** and by email if they choose it. A saved search can put what it finds there too, which is off until it's turned on. A game that's both is said once.
- **It waits two minutes after a game is listed,** so a mistake can be taken down. Games listed before someone followed aren't news.
- **Every rule about who may see a game is asked again when the news is read or sent:** age, blocks, the space's audience and whether it's hidden.
- **A block ends any follow between the two,** and says nothing. Following is up to 50 things.

## Consequences

- Someone who hosts in several spaces is followed in each by itself.
- Whoever follows a person who then leaves the space no longer sees them in the list. It comes back if they do.
- Each new listing is tried against every saved search that tells of new games. That's fine for an instance of the size one server runs, and it'd need another way for a much bigger one.

## Alternatives considered

- **Following an account everywhere.** It's simpler to explain, but it would tell followers which names in different spaces are one person.
- **Telling hosts how many follow them.** It turns hosting into a count to compare, and with few followers it says who they are. Narrator profiles (`COM7`) can ask this again.
- **Following from a profile.** Profiles are for people who share a room or a space, and a listing's reader may share neither.
