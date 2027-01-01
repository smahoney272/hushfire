# 0031. Setups add phases to the plan, and list the rules they show

- Status: Accepted. Extended by [0036](0036-setup-phase-settings.md), which lets a setup set module
  settings on the pack's phases, and by [0038](0038-setups-replace-exits.md), which lets it replace
  a pack phase's exits.
- Date: 2026-12-19

## Context

A pack has one phase plan, which every setup in it shares ([ADR 0009](0009-pack-format.md)). A
setup file says only who can play, which roles it draws from, how screens order them, and the
setup module's settings. Fenlight's two setups, _Low Tide_ and _Long Night_, share one plan, which
is what research 08 asked of a conformance pack. Two things _Long Night_ needs don't fit that:

- **The Powder-keg's game.** When the Powder-keg is executed it doesn't die yet. It plays a game of
  hands with whoever nominated it. If it loses, it dies and so do all but three of the living, who
  then point on a countdown. In Fenlight, an execution ends the day at once and the game goes to
  dusk, which only checks for a winner. The game needs a phase of its own between the two. Adding
  that phase to the shared plan would change _Low Tide_ too: its Narrator would see a control for
  secret choices that no _Low Tide_ character uses.
- **Which rules a setup shows (E11).** Game-model says each interaction rule's text is shown on the
  setup screen and to every player in that game
  ([game-model section 7](../design/game-model.md#7-special-cases)), and _Tidemark_ has global
  rules to show. Fenlight's game abilities serve both setups, so showing every one would put _Long
  Night_'s rules in front of _Low Tide_ players. Deciding by the roles in play would tell the table
  which roles were dealt, which the design rules out.

We chose to let setups have phases of their own, over adding the phase to the shared plan or
leaving the Powder-keg's game to the Narrator. We also chose a `rules` list in the setup file,
over rules declaring their roles or showing only once their roles are dealt. Both change the setup
format, so one decision covers them.

## Decision

A setup file may add to its pack's plan, and may list the rules it shows:

```yaml
# setups/long-night.yaml
plan: # optional: added to the pack's plan for games of this setup
  phases: # phases of the setup's own, written as in pack.yaml
    - id: powder
      modules: [{ module: choices }]
      exits:
        - when: { event: { module: abilities, name: powder-spent } }
          then: { to: dusk }
  exits: # exits added to the pack's phases, by phase
    day:
      - when: { event: { module: abilities, name: fuse-lit } }
        then: { to: powder }
rules: [understudy-takes-the-first-word] # optional: the game abilities whose rules it shows
```

- **A setup's game runs the pack's plan with the setup's additions.** Its phases are added after
  the pack's. Its exits are added to the pack's phases they name, before the pack's own exits, so
  that where both match the same event, the setup's is taken. A setup can't remove or change
  anything the pack's plan has, or add modules to the pack's phases. A setup without `plan` plays
  the pack's plan exactly.
- **Each setup's plan is checked as a pack's is.** The compiler checks the plan each setup makes,
  with the same rules as `pack.yaml`'s: reachability, exits on events that the phase's modules or
  the pack's abilities publish, and `resume` only after an interrupt. A setup's phase can't share
  an id with a phase of the pack's. The modules a setup's phases use count among the pack's
  modules.
- **An exit may name an event the pack's abilities declare,** under the module name `abilities`, in
  a setup's additions and in `pack.yaml` alike. That's how an ability takes the game to a setup's
  phase.
- **`rules` names game abilities.** Each is one of the pack's own `game-abilities`, and its text
  is the pack's `rule-<id>` message, which the base language must have. The setup's rules are
  shown on its role sheet, which everyone can open from the setup's page before a game and from
  the table during one ([table section 7](../design/table.md#7-in-person)). A rule held by the
  game works whether or not the setup lists it, as it does today: the list says what's shown, not
  what applies.
- **The canonical form moves to version 5.** A setup's additions change how it plays, so an engine
  that reads version 4 would ignore them and play a different game. Packs that use neither field
  compile to the same setups as before.
- **Versions.** Under [ADR 0011](0011-pack-versioning.md), changing a setup's phases or exits
  changes how it plays, which needs a major release. Changing its `rules` list changes what
  players are shown, which needs a minor one.

## Consequences

- The Powder-keg is built on a phase of _Long Night_'s own. _Low Tide_'s plan, its Narrator's
  screen and its 144-game digest stay as they are.
- E11 shows each setup's rules on its role sheet. _Tidemark_'s global rules are game abilities
  like any other, listed by the setup that plays them.
- The screen format doesn't change. The role sheet is built from the pack and the setup alone,
  never from a game, so it carries the rules without a new field in the table, and a setup's
  phases are named as the pack's are.
- A pack's checks that abilities can be played run against each setup's plan. An ability is
  refused only if no setup's plan can play it, so one that acts only in a setup's own phase is
  fine.
- A game records its setup, so a replay builds the same plan. A game pinned to an older pack
  version keeps that version's plan ([ADR 0011](0011-pack-versioning.md)).
- Packs repeat phases if several setups need the same one. A pack-level library of optional
  phases that setups switch on would avoid that, and can come later without undoing this.
- A rule from a pack this one depends on can't be listed yet. Homebrew that needs to show one can
  come with its own ADR.

## Alternatives considered

- **Add the phase to the shared plan.** Quickest to build, and no format change, but every setup
  of the pack sees it. _Low Tide_'s Narrator would have a control for secret choices that none of
  its characters use.
- **The Narrator runs the Powder-keg's game by hand.** Nothing shared changes, but the app stops
  running the game at the moment that most needs it, and online players have nothing on their
  screens.
- **Rules declare their roles,** shown when all their roles are on the setup's list. Nothing to
  list per setup, but global rules such as _Tidemark_'s need a second mechanism.
- **Rules show once their roles are dealt.** No setup change, but it tells the table which roles
  are in play.
