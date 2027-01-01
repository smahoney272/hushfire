# 0024. Borrowed abilities and first nights in the night order

- Status: Accepted
- Date: 2026-12-18

## Context

A seat can hold abilities that aren't its role's: copied, granted, stolen, or taken from a player
who died. The ability language already holds these copies, and day actions offer them. The night
order doesn't. It wakes a seat for a step only if the seat's role, or the role it believes it holds,
is the step's role. A borrowed ability never gets a night turn.

Two more gaps sit beside it:

- **A seat woken twice in one slot can answer only once.** This happens in a simultaneous night, or
  with `with-previous`, once a seat holds abilities from two steps.
- **A role gained mid-game has no first night of its own.** `become` with `on-enter: apply` runs the
  new role's first-night abilities at once, wherever that happens, even by day. One that asks its
  new holder to choose can't be answered then, and what it tells arrives out of order.

The ability language is frozen ([ADR 0007](0007-ability-language.md)), so a new `on-enter` value
needs an ADR. Changing its default changes what an existing pack means, which needs a new canonical
form ([ADR 0009](0009-pack-format.md)).

## Decision

### The ability language

- **`become` takes `on-enter: night`:** the seat is owed a first night as its new role. The night
  order gives it a turn in that role's first-night steps, at the next slot that runs them: later the
  same night if one is still to come, or on a later night.
- **`night` is the new default.** `skip`, `apply` and `fac` keep their meanings.
- **What's owed is a truth fact on the seat,** `first-nights`, listing the roles. Only truth viewers
  see it. The night order clears a role from the list once the seat has had its turn.
- **`swap` takes `on-enter` too, with `skip` as its default.** Each seat whose role the swap
  changes enters its new role under the setting, so `on-enter: night` owes both seats a first
  night. Swaps owe nothing by default because a swapped role usually carries on mid-game.
- **`grant` takes `on-enter`, with `night` as its default.** A copy granted once the phase it acts
  in has begun is owed a first night: the night order gives it a turn in its role's first-night
  steps, at the next slot that runs them. That's what most tables do when a seat gains a "you start
  knowing" ability later. The owed copy carries `first-night: true` in the seat's `granted` fact
  until it has had the turn. `skip` gives it none, and `apply` and `fac` run its first-night
  abilities at once, as they do for `become`. A copy granted before the first night needs none.
- **The canonical form moves to version 4,** because a pack that leaves `on-enter` out now means
  something different. Nothing has been released in version 3, so there's no migration. The
  `swap` and `grant` settings are part of version 4, which is still unreleased.

### The night order

Each step gets four settings. The defaults are the ones a table Narrator would usually follow.

| Setting     | Values                      | Default      | What it decides                                                                                                                                |
| ----------- | --------------------------- | ------------ | ---------------------------------------------------------------------------------------------------------------------------------------------- |
| `borrowed`  | `here`, `with-holder`       | `here`       | Where a borrowed copy of this step's abilities wakes: in this step, or in the holder's own role's step (here, if the holder has none tonight). |
| `borrowers` | `alone`, `join`             | `alone`      | For a step its seats take together: whether a borrower wakes alone and chooses for itself, or joins the group and shares its choice.           |
| `doubles`   | `one-choice`, `each-choice` | `one-choice` | For an ability whose copies each run: whether a seat holding it twice chooses once and it runs for each copy, or chooses separately for each.  |
| `newcomers` | `wake`, `skip`              | `wake`       | For a first-night step: whether seats owed a first night as its role wake for it on later nights.                                              |

- **A seat woken more than once in a slot gets a prompt for each turn.** `choose` takes
  `{turn, target}`. A bare target is still the seat's first turn, so nothing that sends one changes.
- **A night's shape still comes from public facts only** ([ADR 0013](0013-release-points.md)).
  Borrowed copies wake in slots that exist anyway, because every listed role gets its slot. A
  first-night step with `newcomers: wake` keeps a slot on later nights only if the pack can make a
  seat that role mid-game, or grant one of its abilities late. That means some `become` sets the
  role by name, or sets a role worked out in play; a `swap` of roles has `on-enter: night`; or a
  `grant` with `on-enter: night` names one of the role's abilities, or one worked out in play.
  That's decided from the pack, so a pack whose roles never arrive mid-game keeps the same nights.
- **A borrower that wakes alone never learns who else holds the role.** Its `woken` event names no
  group.

## Consequences

- A pack can copy, steal, grant and pass on night abilities, and give mid-game arrivals their first
  night, with no Rust. _Long Night_'s Understudy, Ember-taker, Weir-keeper and Stray need this.
- Packs fingerprint differently from version 3, including Folk Werewolf.
- A pack where a role can arrive mid-game gets an extra slot on later nights for each of that role's
  first-night steps. With padding on, every seat wakes for it, whether or not anyone is owed.
- `become` and `grant` owe a first night by default, and `swap` doesn't. Each can be set the
  other way.
- Abilities the Narrator gains, rather than a seat, aren't covered. They wait for the Narrator's
  tools (E7).

## Alternatives considered

- **One fixed rule for where a borrowed copy wakes.** Simpler, but games disagree: most wake it
  where it belongs in the order, and some with its holder.
- **Borrowers always join the group.** Faithful to some games, but it tells the borrower who the
  team is, so it's a setting and not the default.
- **Keep running first-night abilities at once.** No language change, but results could arrive by
  day or out of order, and a choice couldn't be answered.
- **A slot for every first-night step on every night.** No pack check needed, but every pack would
  get empty slots on later nights.
- **Swaps and grants follow one fixed rule.** Simpler, but games treat them differently, so each
  has its own `on-enter`, defaulting to the usual table practice.
