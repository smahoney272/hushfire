# 0036. Setups set module settings on the pack's phases

- Status: Accepted
- Date: 2026-12-20

## Context

A setup can add phases and exits to its pack's plan, but can't change anything the pack's plan
has ([ADR 0031](0031-setups-add-to-the-plan.md)). Module settings live on each phase's module
use, so every setup of a pack plays its shared phases with the same settings.

_Long Night_ needs exile, a setting of the day's vote, for its travellers
([voting.md section 3](../design/voting.md#3-how-a-vote-runs)). _Low Tide_, the other setup of the
same pack, shares the day phase and must play exactly as it does, with its 144-game digest
unchanged. Turning exile on in the pack would put a "call for exile" control in front of _Low
Tide_'s Narrator, and copying the day phase into _Long Night_ would duplicate the whole day.

We chose to let a setup set module settings on the pack's phases.

## Decision

A setup's `plan` may also set module settings on the pack's phases:

```yaml
# setups/long-night.yaml
plan:
  settings: # by phase, then by module: merged over the pack's settings
    day:
      vote: { exile: true }
```

- **Merged over the pack's.** Each key the setup gives replaces the pack's value for that key;
  keys it doesn't give keep the pack's. A module the pack uses with no settings takes the setup's
  as they are. The merge is one level deep: a setting whose value is a map is replaced whole.
- **Only modules the phase already runs.** A setup can't add a module to a pack's phase, as
  before, so naming a phase the pack's plan doesn't have, or a module the phase doesn't run, is
  refused. Settings for a setup's own phases are written on those phases, as in `pack.yaml`.
- **Checked as the pack's are.** The merged settings are checked by each module, with the plan
  the setup makes ([ADR 0031](0031-setups-add-to-the-plan.md)).
- **The canonical form moves to version 7.** A setup's `settings` is left out when empty, so
  packs that don't use it compile to the same setups as before, apart from the version.
- **Versions.** Changing a setup's settings changes how its games play, which is a major release
  under [ADR 0011](0011-pack-versioning.md), like changing its phases or exits.

## Consequences

- _Long Night_ turns exile on for its day phase, in `NL3`, and _Low Tide_ doesn't change.
- The role sheet and screens don't change: settings were never shown, only what they do.
- A setup still can't remove a module or an exit from the pack's plan. If one ever needs to, that
  is a decision of its own.

## Alternatives considered

- **Turn exile on in the pack.** Nothing new to build, but _Low Tide_'s Narrator and players
  would be offered exile, and its digest would move.
- **Copy the day phase into _Long Night_.** No format change, but the whole day is written twice
  and has to be kept in step.
- **Replace the pack's settings whole.** Simpler to explain, but a setup would repeat every vote
  setting to change one, and miss any the pack adds later.
