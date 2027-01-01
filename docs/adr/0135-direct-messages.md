# 0135. Direct messages are for people who know each other, and wait during a game

- Status: Accepted
- Date: 2026-12-30

## Context

[community.md section 7](../design/community.md#7-social) has direct messages between friends and people who share a space.
It names them as the main route for harassment.
[safety.md section 7](../design/safety.md#7-minors) keeps adults and minors from writing to each other outside games, and minors from sending links.
A message that nobody else sees is also a way round a game's rules on who may talk to whom ([ADR 0064](0064-chat-in-rooms.md)), and a way to tie together the names someone uses in different places.

## Decision

- **Friends and people who share a space can write to each other.** `direct_messages` in the safety settings makes that friends only, nobody or anyone.
- **Where anyone can, a stranger writes once and waits.** They can go on once the other lets them. They aren't told if the other doesn't.
- **There's one conversation for each place two people met,** under the names they have there. So two names stay apart until someone says they're one person.
- **Adults and minors can't write to each other.** Minors who are friends or share a space can. They can't send links, and their words go through the same check as names.
- **Being refused for age or a block says the same thing,** so writing to someone never tells which it is.
- **Nobody can write while they're in an online game that isn't over,** whether they play or run it. A game where nothing has happened for two hours doesn't count.
- **Nobody is told that a message was read,** or that the other deleted the conversation.
- **Deleting a conversation is for whoever does it.** Taking back a message hides its words from both. Moderators can read them if it's reported.
- **Messages are deleted after 30 days.**
- **A report goes to the instance's team,** with up to 20 messages before it and 5 after. A space's moderators don't see it, since it happened outside their space.
- **A moderator's chat mute covers these too,** as does the hold after a child-safety report.
- **Someone can start 20 conversations a day** and send 20 messages a minute.
- **A new message is news once** until it's read. The news says who wrote and never what.

## Consequences

- The server stores the words, and whoever has the database can read them. The app says that other players and moderators can't unless one of the two reports it. Operators' privacy information has to say the rest.
- Someone in a long game can't write to anyone until it ends, even about something else. They can still read.
- Two people in a game can still talk in another app. This only stops Hushfire from being the way.
- The page asks the server every few seconds while it's open. There's no connection of its own to keep.
- A moderator of a space can't yet write to a member as one, though the policy allows for it. Nor can a player choose for themselves who may write to them, apart from blocking someone. Both came later ([ADR 0141](0141-writing-as-moderators.md), [ADR 0136](0136-who-sees-what.md)).

## Alternatives considered

- **End-to-end encryption.** A report would rest on what the reporter's device says, and it needs keys that move between someone's devices. It would also hide grooming from the people who have to act on it.
- **One conversation for each pair.** It's simpler, and it tells each that the other's names are one person.
- **Only stopping those in the same game from writing to each other.** A third person can pass it on, and being refused would tell someone that the other is playing.
- **Sending reports to the space they share.** Its moderators would read private messages, and may know both people.
- **Showing that a message was read.** It's an easy way to press someone for an answer.
