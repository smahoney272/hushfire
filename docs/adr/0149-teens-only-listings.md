# 0149. Teens-only spaces can list their games, and no other adult is told

- Status: Accepted
- Date: 2026-12-30

## Context

[Teens-only spaces](0062-teens-only-spaces.md) were found only by a link someone sent. [Public listings](0113-public-listings.md) left them out until it was settled who'd see
theirs, because a list of games full of teenagers is what someone who means them harm would look for.

## Decision

- **A teens-only space can list its games as any other can.** Someone who can change its settings turns it on, and it's off until they do.
- **They're shown to people under 18, and to the adults who help run that space.** To every other adult they don't exist: not in the directory, a search, a calendar, someone's
  page or the news, nor by their address. That includes the instance's own operators and moderators, unless they're vetted and have a role there.
- **It's asked each time one's shown,** like everything else about a listing. Someone who turns 18, or is no longer vetted, stops seeing them, and a game run by an adult the space has
  closed to goes from the directory.
- **A listed game's room closes to them at once too,** even during a game, as the space's other rooms do.
- **An adult who helps run the space can list and run its games.** Someone under 18 still can't list one, unless the instance allows suggesting minors to others.
- **They're never in person, and never in anything public,** such as [the feed](0150-public-feed-of-listings.md).
- **Reports about one go only to people who are vetted,** like every report from the space.

## Consequences

- Ages are declared. An adult who says they're 15 sees these games. They'd also have been let into any teens-only space they had a link to, but now they don't need one. What's left is what
  protects under-18s from each other everywhere here: by default a new account waits a day before it can talk in a listed game, minors and strangers can't be in touch outside games,
  minors' messages can't have links, and anyone can report or block. This is why the flagship keeps teens-only spaces off until it has a vetted team, and an operator should weigh it before
  turning them on.
- Someone in the instance's team who isn't vetted can't look for these to check on them. They see nothing of the space at all.

## Alternatives considered

- **Naming the space and not its games.** It would say where teenagers are without the use of finding a game.
- **Showing vetted adults every space's games.** Vetting says someone may help, not that they need to look around.
- **Making whoever runs the game approve each stranger.** A host can choose that already. An adult who lies about their age would write a good note too.
