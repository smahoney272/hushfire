# 0023. Role categories and count changes in packs

- Status: Accepted
- Date: 2026-12-17

## Context

Setups count roles by category: "7 players: 5 on one team, 2 on the other", or, in Narrator-led
games, a finer split inside a team, such as so many plain helpers and so many awkward ones. Some
roles change those counts while they're in play, with one fixed change or several for the Narrator
to pick from ([game-model section 7b](../design/game-model.md#7b-setups-and-dealing)). The setup
module already supports both, but packs had no way to say them: each role was counted in its team,
and no role could change the counts. Saying them changes the canonical pack form, which needs an
ADR ([ADR 0009](0009-pack-format.md)).

## Decision

- **A pack may declare categories** in `pack.yaml`, next to its teams, such as
  `categories: [helpers, wanderers]`. A role names one with `category:`. A role that names none
  counts in its team, so a pack that doesn't need categories writes nothing new.
- **Category and team are separate.** A role has both, so a role can count as a helper while
  playing for the other side.
- **A role lists every count change it allows** in `adjusts:`, each a map of category (or team, for
  roles counted by team) to how many more or fewer. One entry is a fixed change; several are
  options picked when the roles are dealt, by the Narrator or, without one, the seeded random
  source. Each must add up to zero, so the player count still fits. The compiler refuses one that
  doesn't, or one that names an unknown category.
- **The compiled pack holds each role's category and changes,** and the pack's categories. The
  canonical form moves to version 3. Nothing has been released in version 2, so there's no
  migration.
- **A role's category is one of its facets,** beside its team, so abilities can ask about it.
- **The base language names every declared category** (`category-<id>`), so screens can show it.
- **Changing a role's category or count changes is a major release,** because setups then deal
  differently. A new category is minor and a removed one major, as for teams.

## Consequences

- A setup's count tables can name categories, and roles in play adjust them, with no Rust.
- An expansion can use its dependency's categories, as it uses its teams.
- Packs fingerprint differently from version 2, including Folk Werewolf, whose roles now carry
  their team as their category.

## Alternatives considered

- **Categories and changes in each setup's settings.** No format change, but every setup using a
  role would repeat how it counts, and two setups could disagree about the same role.
- **Category instead of team.** Simpler, but a role counted with one side and playing for the
  other couldn't be written.
- **Any count change the Narrator likes.** Flexible, but a role's text would no longer say what it
  does, and the pack couldn't enforce it.
