# 0020. Abilities in packs

- Status: Accepted
- Date: 2026-12-16

## Context

Packs could say which roles a game has, but what each role does was Rust code. A new role needed a
new version of the engine, against the goal that games are data. The ability language
([ADR 0007](0007-ability-language.md)) existed but nothing ran it in a real game. Carrying abilities
changes the canonical pack form, which needs an ADR ([ADR 0009](0009-pack-format.md)).

## Decision

- **A role's file lists its abilities,** written out or as a preset with arguments. Files in
  `rules/` hold what belongs to no role: shared abilities, abilities the game itself has, pack
  presets, overrides and declarations.
- **The compiled pack holds finished abilities.** Presets are expanded, so a preset that changes
  later can't change a game already compiled. The canonical form moves to version 2. Nothing has been
  released in version 1, so there's no migration.
- **Modules decide who has a turn and when. Abilities decide what a turn does.** The night order
  runs the abilities of each step's role, the last shot runs the one its settings name, and day
  actions run the abilities a day phase lists whenever their holders use them.
- **A module can publish the language's own events** when it's been given the pack's rules. The engine
  checks each against what the language and the pack declare about who sees it.
- **Changes to the truth happen at once. What players learn waits** for the module's release point
  ([ADR 0013](0013-release-points.md)). Deaths are announced by the module, never by the ability.
- **A choice an ability doesn't allow does nothing,** and nobody is told it was refused. A refusal
  could reveal something the player doesn't know.
- **What a module can't run is refused when the pack compiles.** For now:
  - A night turn asks its holder for one choice at most: one seat or several, or an option such
    as a role. It may ask the Narrator for as many choices as it needs, and with
    `narrator-choices: ask` the slot waits for their answers.
  - A rule the night runs as the game's own turn asks only the Narrator, as for a night turn
    ([ADR 0032](0032-the-night-runs-the-games-rules.md)).
  - The last shot asks for one seat.
  - A day action asks its user for one choice at most, then any other seats it names, one at a
    time, and the Narrator. It doesn't ask a team or every seat at once. One that anyone may
    claim is public and asks its user for one seat at most. Different players' actions may wait
    for answers side by side, each resolving when its own answer arrives; a player whose action
    waits can't use another.
  - `after`, `call` and `until: next` aren't run by any module.
- **A release that changes any ability is a major one,** because a role then plays differently.

## Consequences

- A role made from what the language offers needs no Rust. Werewolf's abilities are now in its pack,
  and the built-in ones are gone.
- An ability whose choices leave out the dead gives nothing for a seat killed earlier the same night,
  which hints at the death. The night order's docs say to leave that condition out.
- A player voted out raises the language's `death` event, with the cause `execution`. An ability can
  react to any death, only to being voted out, or only to other deaths, and can stop a death.
- The vote raises events abilities hear: the start of voting, each nomination before its vote
  opens, each ballot, each vote's result and the end of the day's voting. An ability's death with
  the cause `execution` is the day's execution. Statics answer the `vote-weight` and `nominations`
  queries, and an intercept on `vote-closed` changes a result.
- The end check runs the `win` step. The first result abilities declare ends the game at the next
  check, before any of the check's rules: a win or shared win for the teams named (a seat counts
  for its team), a loss that hands the win to every other team, or a draw. An intercept on
  `team-won` blocks a win, and the game goes on, or changes who won, in the order of its layer. A
  winner the Narrator declares isn't intercepted.
- A seat with a `believes` fact, which the setup writes, also holds the abilities of the role it
  believes it holds. Those copies always malfunction, their statics are off, and the `abilities`
  facet leaves them out. The night order wakes the seat with that role. Once the setup announces
  its role list, the language's roles in and out of play come from that list, not from every role
  in the pack.
- Day actions are public or private. A public one is seen by everyone as it's used. An ability whose
  `act` trigger names a `claim` may be used by any living player, who says they hold that role:
  everyone sees the same use, and only a real holder's does anything. Each player is told
  privately which actions they may use. A death an action causes is announced at once, and the
  module publishes `day-death`, so a plan can check for a win and resume the day.
- More prompts, such as two seats, a role or free text, need the night order and the screen to
  offer them first. Each is an addition to this decision, not a change of it.
- The compiled pack is larger, and the same ability written by hand or from a preset gives the same
  fingerprint.

## Alternatives considered

- **Keep presets in the compiled pack.** Smaller, but a game's rules would depend on the preset
  library it runs with.
- **One module that runs every ability.** Less code in the others, but it would need its own idea of
  turns, order and release, which the night order already has.
- **Refuse a choice the ability doesn't allow.** Clearer for players, but the refusal leaks.
- **Accept every ability and skip what can't run.** Authors would find out in play.
