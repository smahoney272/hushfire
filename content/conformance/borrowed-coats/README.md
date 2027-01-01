# Borrowed Coats

Conformance content for the one night and role swap family (`docs/design/game-coverage.md`): one night at an inn, where your coat says who you are and may not be yours by morning.
For 5 to 8 players.

It isn't a game instances offer by default. Names, wording and setting are original
(see `CONTENT_POLICY.md`).

## What it tests

- Everyone is dealt a coat, and the spare coats hang on a rack that belongs to nobody.
- Roles wake in a fixed order, by the coat they went to bed with. The clerk looks, the pickpocket, the valet and the sleepwalker swap, and the porter looks last.
- Players aren't told when somebody else moves their coat. The valet doesn't see the coats, and the sleepwalker doesn't see their new one.
- There is one vote, in the morning, and nobody is out of the game before it.
- Whoever has a smuggler's coat by then is a smuggler, whatever they were dealt. The house also wins by searching nobody when every smuggler's coat is on the rack.
- The stowaway wins alone by being searched.

Its scenarios are in `crates/hushfire-scenario/games/borrowed-coats-cloakroom/`.

## Releases

### 0.1.0

- The first version.
