# 0136. Each person chooses who can reach them, and never says so to whoever they keep out

- Status: Accepted
- Date: 2026-12-30

## Context

[community.md section 7](../design/community.md#7-social) lets each player choose who sees their friends list, their status and their past games, and lets them tighten who can write to them.
While someone is seated, their status is only "In a game".
Friends know each other by the name where they met ([ADR 0134](0134-friends.md)), and someone may go by other names elsewhere.
[safety.md section 7](../design/safety.md#7-minors) keeps adults and minors from being in touch outside games.

## Decision

- **Four choices, on one page:** who can write to someone, who can ask to be friends, who sees that they're in a game, and who sees the friends they have in common.
- **They only narrow the instance's and space's rules.** Someone can't let in anyone those keep out.
- **Being kept out looks like any other refusal.** Whoever writes or asks is told what they'd be told for a block or an age. Whoever looks sees nothing, which is also what they see when there's nothing.
- **Writing goes both ways.** Whoever keeps some people from writing to them can't write to those people either, since nobody could answer. They're told that it's their own choice.
- **Friends in common, not a list of friends.** Someone sees only people who are their friends too, by the names they know them by. It shows only if both of the others show it, since a friendship is both people's.
- **"In a game" is the only status.** It never says which game, or anything about it. There's no "online now" or "last seen".
- **What someone does is shown only to those who may be in touch with them.** So adults and minors don't see it of each other, whatever they chose.
- **To begin with,** friends see that someone is in a game, nobody sees friends in common, and writing and asking follow the rules where they are.

## Consequences

- Nobody can look at someone's whole list of friends, and nothing tells a stranger about anyone.
- Two friends who both know someone may still not see that they do, until both show it.
- Someone who watches when two names are in a game could guess that they're one person. Whoever minds can show it to nobody.
- Past games aren't shown to anyone, because they aren't kept yet. Their choice came with them ([ADR 0151](0151-your-games-and-what-others-see.md)).
- "Everyone" isn't offered for what someone does, since there's no page where a stranger would see it. Narrator profiles (`COM7`) may need it.

## Alternatives considered

- **Showing whole lists of friends.** They'd give names from other spaces to people who aren't there, and say who knows whom about people who didn't choose it.
- **Showing who's online.** It helps to get a game together, and it also lets someone watch another person's day. Listings and matchmaking find a game without it.
- **Telling whoever writes that the person takes no messages.** It's kinder when there's no block, and then a different refusal would mean a block or an age.
- **Letting someone write to people who can't write back.** It suits announcements, which spaces and news do already.
