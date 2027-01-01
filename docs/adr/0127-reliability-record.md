# 0127. A record of whether people come to games they have a seat in

- Status: Accepted
- Date: 2026-12-29

## Context

A game with 8 seats can't start with 5 people. [community.md section 5](../design/community.md#5-trust-and-reputation) wants late cancellations and
no-shows kept for six months and shown to whoever decides who plays, and nothing that works as a rating. A record like that has to be
right, because someone can lose a seat over it, and people who play games about lying will look for ways to use it against each other.

## Decision

- **It holds three facts:** someone came, gave up their seat in the last day before the start, or didn't come. There's one for each listed game, with which game it was and when. What
  the listing said, where it was and who ran it aren't kept.
- **Whoever runs a game sees totals,** for the people who took a seat in it, asked for one or wait for one: how often they gave up late, how often they didn't come, and
  whether they're new to listed games, have come to some (3) or to many (15). It's never how many. They don't see it for someone they've only invited, or inviting people would
  be a way to look them up.
- **Nobody else sees it,** except its owner, who sees each game. Taking a seat says that it's shown, and to whom.
- **It's forgotten after six months,** and goes with the account. It's in the account's download.
- **Online, the server knows who came.** Someone who came to the room's door came, even if they weren't let in. Being kept out because of a block or a full room isn't
  their doing, and whoever runs the game isn't told of it.
- **In person, whoever runs the game says who didn't come.** Everyone else is taken to have come.
- **Not coming counts only if the game was played:** the room was opened and a game started in it.
- **Whoever runs the game can say that it isn't to count,** from the start until the listing goes a day later. Only then is anything written down.
- **Someone is held only to a time they agreed to.** Nothing counts if the start moved and they haven't said they're still coming, or if a request of theirs was accepted
  in the last day, unless they've said since that they're coming. A seat that goes because they didn't answer doesn't count either.
- **They're told before they give up a seat late.** Taking a seat in the same game again undoes it.

## Consequences

- Someone who runs a game in person can say that a person didn't come when they did. That person sees it on their own record a day later, and can't answer it. It's one of a
  total that only people who run games see, and it goes in six months.
- Someone who blocks whoever runs a game loses their seat and has nothing on their record.
- It doesn't say anything about people who leave a game half way, which is often a phone running out.
- A listing that's taken down after the start leaves nothing on anyone's record.
- Spaces couldn't change the 24 hours until [ADR 0130](0130-a-spaces-cut-off.md), and their moderators don't see the record because they aren't shown who asked for a seat.
- Someone can show how often they gave up a seat or didn't come on their profile page ([ADR 0151](0151-your-games-and-what-others-see.md)). It leaves out the band, which comes from
  how many games they came to.

## Alternatives considered

- **A score or a percentage.** It would be read as a rating of the person, and one missed game out of two would look like many.
- **Telling whoever runs a game which games someone missed.** It would tell strangers where they'd been and when.
- **Letting anyone at the table say who didn't come.** It would be a way to hurt someone who won.
- **Keeping people with a poor record out by a rule.** The design leaves that to a person, who can read a note as well.
