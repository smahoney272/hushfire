# 0115. Team missions are four modules

- Status: Accepted
- Date: 2026-12-29

## Context

[game-coverage.md](../design/game-coverage.md) wants games where a leader proposes a team, everyone votes on it, and the team helps or harms
in secret. Secret-government games share most of that: a rotating leader, a partner who needs approval, and a count of failed votes. The
standard library had none of it (`FAM1`), and settings are part of the pack format, so their shape is worth recording.

## Decision

- **Four modules, each useful alone:** `leader`, `proposals`, `contributions` and `tracks`. The pack's phase plan joins them, so a game can leave
  one out or put a phase of its own between them.
- **They meet through three facts:** who leads, the team chosen, and where the tracks stand. None calls another.
- **Each works out where it is from its own events in the log,** rather than from working facts. Going back a step can't leave it out of
  step, and a player's screen is worked out the same way from the events that player saw.
- **Who has answered is as secret as the answer.** Until the last vote or contribution is in, only that player and the Narrator know they've
  answered.
- **A contribution's result has totals and never names,** in every setting. A pack can hide the totals too. Only the Narrator is told who harmed.
- **Whoever never answers counts as helping, or as not approving.** The result doesn't say that anyone was missing.
- **Tracks count public events over the whole game,** and an end-check rule, `track-reaches`, wins on one. Abilities hear a track reach a step.
- **The compiler refuses a track that counts an event its module doesn't publish,** and an end check that waits for a track nothing counts.

## Consequences

- A pack can be written for team missions with no script. The conformance pack is `FAM2`.
- `may-harm` goes by a player's true team, so what they're offered tells them. A game where players may be wrong about their own team has to
  leave it out.
- Tracks are told in the story and not yet drawn on the table, which needs a change to the [screen format](0019-screen-format.md).
- The reveal at the end of a game says who harmed ([ADR 0123](0123-secret-deeds-in-the-reveal.md)). Until then only the Narrator knows.
- Decks, claims with a response window, staged dealing, trials and scoring over rounds are still to come in `FAM1`.

## Alternatives considered

- **One `missions` module.** Simpler to set up, but the secret-government family would need a second copy of leaders and votes.
- **The `vote` module, with a team as the nominee.** Its settings are about putting someone out, and most mean nothing for a team.
- **The `choices` module for contributions.** The Narrator starts its rounds by hand, and its results name who chose what.
- **Counters in the ability language for tracks.** They work, but every pack would write its own, and the end check couldn't see them.
