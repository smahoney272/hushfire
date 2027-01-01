# 0082. Preferences in the deal

- Status: Accepted
- Date: 2026-12-26

## Context

[Game model section 7b](../design/game-model.md#7b-setups-and-dealing) lets players say what they'd rather be dealt: nothing complicated on their first night, or not the team that has to lie. It also says these are never hard rules,
because a rule tells the table something. If it's known that Cai asked not to be a werewolf, and that always works, Cai isn't a werewolf.

## Decision

- **A wish makes a role less likely, never impossible.** The dealer draws roles as always, weighs sixteen ways of seating them, and picks one at random. Each player with a role they'd rather not have makes a way four times less
  likely.
- **Which roles are in play has nothing to do with wishes.** Only who gets them does. The role count and the roles seen in play say nothing about who asked for what.
- **A wish is one of two things:** something simple, or not a team. A pack says which roles ask more of whoever plays them, with `complex: true`. It's a judgement about playing the role, and changes no rule, so it's a patch release.
- **Only the Narrator is told.** While they review the deal, they see who has a role they'd rather not, and can swap it. Players' screens never say anyone has a wish.
- **Wishes are saved with the game,** because the same seed and settings always have to give the same deal. A game with none deals exactly as it did before.

## Consequences

- In person, the Narrator notes what people have asked for as they start the game. Online, each player chooses for themself in the lobby, and only their own devices show it. The Narrator hears of it only if the deal goes against it. A game the rules run tells nobody.
- An online choice is kept while the player is in the room, counts from the next game, and is in their data download.
- When everyone has the same wish, it makes no difference, which is fair.
- Dealing by hand ignores wishes, but the Narrator still sees whose the deal goes against.
- Access needs, such as never being given a role that needs voice, wait until there are such roles.

## Alternatives considered

- **Always keeping to a wish.** It gives everyone at the table a certainty about that player.
- **Changing which roles are in play to suit.** The table can often see which roles are in play, so it could work out who had asked.
- **Letting players rank every role.** More to fill in, and a strong ranking is a hard rule again.
