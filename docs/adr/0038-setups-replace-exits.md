# 0038. Setups replace a pack phase's exits

- Status: Accepted
- Date: 2026-12-20

## Context

A setup can add phases and exits to its pack's plan ([ADR 0031](0031-setups-add-to-the-plan.md))
and set module settings on the pack's phases ([ADR 0036](0036-setup-phase-settings.md)). It can't
change or remove the pack's exits: the exits it adds are tried first, but the pack's own still
fire.

_Long Night_'s Hangman's mate may nominate again after the day's first execution. Fenlight's day
phase leaves for dusk on the vote's `executed` event, so the day would end before a second
nomination could be made. _Long Night_ is a setup of Fenlight, so its day is that same phase.
_Low Tide_, the other setup, must play exactly as it does, with its digest unchanged.

We chose to let a setup replace a pack phase's exits.

## Decision

A setup's `plan` may replace the exits of a pack's phase:

```yaml
# setups/long-night.yaml
plan:
  replace-exits: # by phase: these exits instead of the pack's own
    day:
      - when: { event: { module: vote, name: voting-ended } }
        then: { to: dusk }
```

- **Instead of the pack's, whole.** The phase's exits are exactly the setup's list, in its order.
  The pack's exits for that phase are left out, including ones the setup still wants, which it
  writes again.
- **Added or replaced, not both.** A phase in both `exits` and `replace-exits` is refused, since
  "added before the pack's" means nothing once the pack's are gone.
- **Only phases the pack's plan has.** Naming another phase is refused. A setup's own phases
  have their exits written on them.
- **Checked as the pack's are.** The plan the setup makes is checked whole, as before. Every exit
  names a phase that exists and waits for an event its phase publishes. Every phase has an exit,
  can be reached from the start, and can lead to the end of the game.
- **The canonical form moves to version 8.** A setup's `replace-exits` is left out when empty,
  so packs that don't use it compile to the same setups as before, apart from the version.
- **Versions.** Changing a setup's replacing exits changes how its games play, which is a major
  release under [ADR 0011](0011-pack-versioning.md), like any change to its plan.

## Consequences

- _Long Night_'s day can wait for the vote's end of voting instead of its first execution, in
  `NL3`, and _Low Tide_ doesn't change.
- A setup can now change its pack's flow, not only add to it. A reader of a setup has to check its
  `replace-exits` to know how a phase ends, which the setup file shows in one place.
- A setup still can't remove a module from the pack's plan.

## Alternatives considered

- **Change Fenlight's pack so its day leaves on the end of voting in every setup.** No format
  change, but every Fenlight game gains a new event, so _Low Tide_'s digest moves and Fenlight needs
  a major release.
- **A `stay` transition that cancels a pack's exit.** A smaller format change, but stranger to
  read: the engine's plan gains a transition that does nothing, and every tool that reads exits has
  to learn it.
