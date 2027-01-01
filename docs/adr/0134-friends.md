# 0134. Friends know each other by the name where they met

- Status: Accepted
- Date: 2026-12-30

## Context

[community.md section 7](../design/community.md#7-social) has friends, who are mutual, and a list of those someone played with, to make a friend of someone after a good game.
[safety.md section 7](../design/safety.md#7-minors) keeps adults and minors from befriending each other.
People can go by another name in each space and room, and nothing else says that two names are one person.

## Decision

- **Someone can ask a member of a space they share, or someone they've played with online** in the last 30 days. There's no search for people.
- **Each knows the other only by the name they had where they met.** The list of friends doesn't show an account's profile.
- **A no is silent.** Whoever asked still sees that they asked. Asking again within 30 days reaches nobody. Whoever said no can ask instead, and then they're friends.
- **Two who ask each other are friends at once.** Either can end it at any time, and the other isn't told.
- **Every refusal says the same thing,** whether it's for age, a block or the other's settings, so that asking doesn't tell anyone which.
- **Minors aren't in anyone's list of people they've played with,** and theirs is empty. Two minors can befriend each other from the members of a space they share.
- **A block ends it all:** friendship, requests both ways, and being in each other's list.
- **Someone can ask 20 people a day** and have 500 friends. A request nobody answers is deleted after 30 days, and so is having played together.
- **Requests and yeses are news,** in the app and by email if they choose it. So there's news wherever there are accounts, and not only where games are listed.

## Consequences

- Someone met in two places is in the list once, by the name they had when they became friends.
- A name that changes later stays as it was in friends' lists.
- Whoever asks and hears nothing can't tell a no from someone who hasn't looked.
- Only games in online rooms count as playing together, and only for people with an account.
- Whom someone played with isn't in their download by name. It says how many, since the names are other people's.

## Alternatives considered

- **Finding people by name or by a code.** Search lets anyone look for one person, and lets adults look for minors. A code can come later if people miss it.
- **Telling whoever asked that it was a no.** It's clearer, and it invites an argument.
- **Showing each other's profile.** It would tie together names that someone chose to keep apart.
