# 0181. Looking after a space

- Status: Accepted
- Date: 2026-12-31

## Context

[community.md](../design/community.md) promises two things to the people who look after a space. Its moderators can keep private notes on members, where today a note belongs to a case. And someone can learn to run games as a "Trainee Narrator", who runs them only with a co-Narrator, which [ADR 0061](0061-custom-roles.md) left until there were co-Narrators.

A note about someone that they aren't told of is easy to misuse, so it needs limits.

## Decision

### Notes about members

- **A space's moderators can write notes about its members,** on the space's page. Everyone who moderates that space reads them, and nobody else: not its Narrators, another space's moderators, or the instance's team.
- **Nobody reads, writes or removes one about themself,** even if they become a moderator later. The space's log keeps from them that there was one.
- **The member isn't told,** as with a note on a case. The page says so beside the notes, asks for what happened rather than opinions, and says how long they're kept.
- **Writing and removing one is logged,** without what it said. Any of the space's moderators can remove one.
- **They're deleted after a year,** and when the account they're about, or whoever wrote them, is deleted. They stay if the member leaves, because people come back.
- **A note has up to 500 characters, and a member up to 50 notes.**
- A download of someone's data has the notes they wrote. It leaves out those about them, as it does the notes on cases. An operator who's asked for more decides that ([deploy/README.md](../../deploy/README.md)).

### Learning to run games

- **It's something a [role a space makes](0061-custom-roles.md) can let people do,** beside running games, so a space can call it what it likes. It takes no adult, as running games doesn't.
- **Someone learning can open a room and set its game up. They can't start it** until someone who may run games there is connected and helps run it. Only they're told so, in the lobby.
- **Whoever helps them stays until the game is over,** unless the lead changes hands. If they lose their connection, the game goes on.
- **They can take the lead at any time,** without waiting for the learner to be gone, and can give it back.
- **Someone learning can be handed the lead** while someone who may run games stays beside them.
- **They can't list games,** and may open a room that the rules run, where nobody has to know how.

## Consequences

- An operator can read notes in the database, as they can everything there, and may have to hand them over if the member asks for their data.
- Someone learning sees everything in the games they run, as any Narrator does. A space should give the role to people it trusts with that.
- A private room has no roles, so anyone can still run a game there.

## Alternatives considered

- **Telling the member that there's a note.** It would be fairer to them, and moderators would keep their notes somewhere with no limits instead.
- **Notes the instance's team can read.** They'd learn more about people than their work takes. A report still reaches them with what they need.
- **A built-in Trainee Narrator role.** Every space would see one more role that few use.
- **Stopping the game when whoever helps goes.** The players would pay for it.
