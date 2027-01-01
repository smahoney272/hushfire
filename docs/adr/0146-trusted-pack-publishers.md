# 0146. An operator can trust someone's packs, so they don't wait

- Status: Accepted
- Date: 2026-12-30

## Context

Decision 6 of the [overview](../design/README.md#decisions-so-far) lets an operator grant someone the right to publish packs without waiting. Checks still run on every upload,
and the status can be taken back. Until now a pack waits for an operator in two cases ([ADR 0100](0100-installing-packs.md)): when a space wants one with scripts, and when a
space asks for its pack to be offered to everyone.

Scripts only calculate. They see what the game hands them, and a limit stops one that runs too long ([ADR 0105](0105-scripts-calculate.md)). So the wait is mostly about taste and
care, which someone can earn.

## Decision

- **An operator trusts an account, in the console,** by its email address or id. They can stop at any time. Both are in the audit log.
- **It's the person who's trusted, not the space.** Someone else who adds packs for the same space still waits.
- **It doesn't let them add packs anywhere new.** They still need a role that adds packs in a space.
- **A pack with scripts that they add to a space is played there at once.** It's checked as any other is.
- **When they ask for a space's pack to be offered to everyone, it is,** at once. The whole check runs again first, against what the instance has.
- **Three things still wait for an operator** when a pack is to be everyone's: one that can't be installed as it is, one with the name of a pack the instance has already,
  and one with words that aren't allowed where the rules are strictest. The space that added it may have looser rules than others.
- **Stopping changes what they add next.** What they've published stays, and an operator can remove or take down any of it.

## Consequences

- An operator answers for packs they didn't read. The instance's log says who published each.
- Once a pack is everyone's, a new version of it goes through an operator, as only the instance can update what it has.
- Whether an account is trusted is in its download, and goes when the account does. Besides them, only operators and those who can read the audit log are told.
- Packs with pictures lose nothing they had: a space's pictures aren't kept, so an operator still uploads a pack that needs them.

## Alternatives considered

- **Trusting a space.** Its owner could give anyone the role that adds packs, and with it the operator's trust.
- **Trusting by itself after so many packs are agreed to.** Someone could earn it with small packs and then use it once.
- **Letting them replace a pack that's everyone's.** One person's mistake would change games in every space, with nobody having looked.
