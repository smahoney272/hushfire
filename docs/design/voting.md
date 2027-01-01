# Voting

This section describes how a game's day vote works:

- the two styles of day vote, and what each needs;
- the settings a pack and setup use to pick one;
- how a vote runs, and what it records;
- weights, dead players' votes, and abilities that change a vote;
- what each person sees while a vote happens;
- voting at a real table;
- voting with a keyboard and a screen reader.

It's written for contributors. Read it with [game-model.md](game-model.md), which describes
modules, settings and player states, and [screen-format.md](screen-format.md), which describes
what a screen receives. The module is `crates/hushfire-stdlib/src/day/vote`, and its tests in
`crates/hushfire-stdlib/tests/vote.rs` are the reference for how each setting behaves.

## At a glance

- **One module runs every day vote:** `vote` in the standard library. A pack picks the style and
  its details with settings in its phase plan.
- **Two styles.** In the **folk style**, everyone picks a living player and the most votes is out.
  In the **Narrator-led style**, players nominate, the table votes yes or no on each nominee, and
  at most one nominee is executed when the day's voting ends.
- **Every common difference is a setting:** who sees ballots and when, voting together or round
  the circle, what passing takes, ties, abstaining, changing a vote, nomination limits and dead
  players' votes.
- **Weights are facts on seats,** so an ability can make one player's vote count double.
- **Players learn about a vote only through its events,** each with fixed visibility. With secret
  ballots, only the totals are ever public. The Narrator always sees every ballot.
- **At a real table,** the Narrator taps each raised hand and the module counts.
- **A vote is fully playable by keyboard and screen reader,** and no ballot or result is shown by
  colour alone.
- **A vote can only announce its result** (`outcome: announce`), for votes that don't execute:
  everyone is told who was chosen, and the pack decides what it means.
- **All five choices in section 9 are decided and built** (`AUT7`): more tie rules, per-seat changes, outcomes other than execution, where dead players' votes live, and what a vote announces.

## 1. Two styles of day vote

### The folk style

Folk Werewolf and Mafia end each day with one vote. Everyone talks, then each voter points at one
living player, and whoever has the most votes is out. Groups differ on the details:

- **What it takes:** the most votes (plurality), or more than half of the living (majority).
- **Ties:** nobody is out, or one of the tied is picked at random.
- **Abstaining:** whether a voter can vote for nobody, so "no elimination" can win.
- **Changing a vote:** whether a voter can move their vote until the vote closes.
- **Secret or open:** whether everyone sees each vote as it's cast, only at the end, or never.

In the module this is `kind: choose`. One vote opens when the phase starts, every voter picks a
living player (or nobody, if skipping is allowed), and it closes when everyone has voted or when
the Narrator, the host or a timer closes it.

Folk Werewolf, the first game, uses:

```yaml
- module: vote
  settings: { kind: choose, needed: plurality, ties: no-one, reveal: role }
```

The most votes is out, a tie spares everyone, and the executed player's role is announced.

### The Narrator-led style

Narrator-led games run a day of nominations:

- each player may **nominate once a day**, and each player may **be nominated once a day**;
- the table votes **yes or no** on each nominee, usually by raising hands round the circle;
- a nominee needs **at least half of the living** to vote yes;
- a later nominee must **beat the leader** to take their place, and **a tie means nobody** is
  executed;
- **dead players hold one vote** for the rest of the game, spent when they vote yes;
- **at most one execution a day,** when the Narrator ends the day's voting.

In the module this is `kind: nominate` with these settings:

```yaml
- module: vote
  settings:
    kind: nominate
    order: round
    needed: at-least-half
    ties: no-one
    resolve: end-of-day
    dead-votes: once
```

Nomination limits of one each are the default. Section 8 lists the variants (V2 to V10) and how
far the module covers them.

## 2. Settings

Settings come in the usual layers: the pack sets defaults and limits, the setup adjusts them, and
the Narrator can change them live ([game-model section 6](game-model.md#6-automation-settings)).
Every setting is optional.

| Setting                   | Values                                                                                | Default           |
| ------------------------- | ------------------------------------------------------------------------------------- | ----------------- |
| `kind`                    | `nominate`: yes or no on each nominee. `choose`: one vote between players             | `nominate`        |
| `order`                   | `together`, or `round`: one seat at a time, starting after the nominee                | `together`        |
| `ballots`                 | `open`, `hidden-until-close` or `secret`                                              | `open`            |
| `needed`                  | `plurality`, `more-than-half`, `at-least-half`, or a whole number from 1              | `more-than-half`  |
| `ties`                    | `no-one`, `random` from the game's seed, `runoff` or `narrator` (below)               | `no-one`          |
| `resolve`                 | `at-once`, or `end-of-day`: only the day's leader is executed. Nominate only          | `at-once`         |
| `skip`                    | Whether a voter may abstain, or vote for nobody when choosing                         | `false`           |
| `seconds`                 | How long a vote stays open before it's counted as it stands, a call to exile included | until it's closed |
| `change-votes`            | Whether a ballot can change until the vote closes. Not with `round`                   | `false`           |
| `nominations`             | `public`, or `private`: only the Narrator hears of one (below). Nominate only         | `public`          |
| `nominations-per-seat`    | How many nominations each player may make in a day, 1 to 100                          | 1                 |
| `nominations-per-nominee` | How many times each player may be nominated in a day, 1 to 100                        | 1                 |
| `dead-votes`              | `none`, `once` (for the rest of the game, spent by a yes or a pick) or `full`         | `none`            |
| `dead-abilities`          | `ignored`, or `count`: what abilities grant a dead player counts (below)              | `ignored`         |
| `outcome`                 | `execute`, or `announce`: everyone is told who was chosen, and nobody dies            | `execute`         |
| `exile`                   | Whether anyone may call for a traveller's exile, beside the day's vote (below)        | `false`           |
| `reveal`                  | A seat fact announced when that seat is executed, such as `role`. Not with `announce` | nothing           |

**How passing is counted:**

- **Halves are of the living,** even when dead players vote. With six alive,
  `at-least-half` takes three and `more-than-half` takes four.
- **Plurality** on a nominee means more yes than no. When choosing, it means the most votes.
- **Nothing passes with no votes,** whatever the setting.
- **Totals are weighted** (section 4). An abstention counts for nothing.
- **Voters who haven't voted when the vote closes** count for nothing, as if they'd abstained.

**How a tie is settled:**

- **`runoff`** opens one more vote, between the tied players only. It's always a vote between players,
  even after nominations, and the most votes wins whatever `needed` says. It has the whole of `seconds`
  again. If it's a tie too, nobody is out.
- **`narrator`** tells everyone who tied, and the Narrator picks one of them or nobody. Until they do,
  nobody can be nominated. A game without a Narrator plays it as `no-one`.
- **A dead player's one vote** is spent by the first vote they cast it in, so they may have none for a
  runoff.

**Combinations refused when a pack is compiled:** `change-votes` with `round` order (a turn can't
come back), and `resolve: end-of-day` with `choose` (there's only one vote).

## 3. How a vote runs

### Commands

| Command     | Sent by                                     | Does                                                                  |
| ----------- | ------------------------------------------- | --------------------------------------------------------------------- |
| `nominate`  | A living player, or the Narrator            | Opens a vote on a living nominee. The Narrator may name who nominated |
| `vote`      | A voter, or the Narrator for a seat         | Casts `yes`, `no`, `skip` or a seat                                   |
| `close`     | The Narrator, the host, or a timer's policy | Closes the open vote now                                              |
| `resolve`   | The Narrator, the host, or a policy         | Ends the day's voting, executing the leader if there is one           |
| `execute`   | The Narrator                                | Executes a living seat without a vote                                 |
| `break-tie` | The Narrator                                | With `ties: narrator`, executes one of the tied, or nobody            |

- **Only one vote is open at a time.** A nomination while one is open is refused.
- **A host can close a vote and end the day's voting,** because neither needs hidden information
  ([engine section 2](engine.md#2-who-runs-the-game)). A host can't nominate, vote for a seat or
  execute.
- **Who may vote** is fixed when the vote opens: the living, plus dead players the `dead-votes`
  setting allows. The list is public.
- **Round order** starts at the seat after the nominee, so the nominee votes last. When choosing,
  it starts at the first seat. A ballot out of turn is refused.
- **A vote closes by itself** once everyone has voted, unless votes can change. Then only the
  Narrator, the host or a timer closes it.
- **With `resolve: at-once`,** a passing nominee is executed straight away and voting is over for
  the day. **With `end-of-day`,** a passing nominee becomes the leader if they have the most yes
  votes so far, or ties with the leader. The execution waits for `resolve`.

### Events

Each event's visibility is fixed, and tested in `tests/vote.rs` (invariant 1 in `AGENTS.md`).

| Event             | Seen by   | Says                                                                                                                      |
| ----------------- | --------- | ------------------------------------------------------------------------------------------------------------------------- |
| `vote-opened`     | everyone  | the nominee and who nominated, if any, who may vote, who a runoff is between, and what it needs if that isn't the setting |
| `vote-turn`       | everyone  | whose turn it is, in round order                                                                                          |
| `ballot-cast`     | everyone  | a seat and its ballot, with open ballots                                                                                  |
| `voted`           | everyone  | that a seat voted, with hidden or secret ballots                                                                          |
| `ballot-recorded` | the voter | their own ballot, with hidden or secret ballots, and whether it spends their one vote as a dead player                    |
| `vote-closed`     | everyone  | the totals, whether it passed, and every ballot unless secret                                                             |
| `vote-tied`       | everyone  | who tied, while the Narrator chooses between them                                                                         |
| `leading`         | everyone  | who the day's execution would fall on now, and their votes                                                                |
| `executed`        | everyone  | the seat                                                                                                                  |
| `no-execution`    | everyone  | that the day's voting ended with nobody executed                                                                          |
| `chosen`          | everyone  | the seat, with `outcome: announce`                                                                                        |
| `none-chosen`     | everyone  | that the day's voting ended with nobody chosen, with `outcome: announce`                                                  |
| `exile-called`    | everyone  | the nominee, who called for it if anyone did, and who may support it                                                      |
| `support-given`   | everyone  | a seat's support or not, whatever the `ballots` setting                                                                   |
| `exile-closed`    | everyone  | the support given, the support needed, and whether it passed                                                              |
| `exiled`          | everyone  | the seat                                                                                                                  |
| `ballots-today`   | everyone  | who sees today's ballots, when abilities change that                                                                      |
| `voting-resumed`  | everyone  | that the day's voting goes on after its execution, and which seats may still nominate                                     |

Abilities hear more (section 4). These events are for them and the Narrator only:

| Event                 | Seen by     | Says                                                               |
| --------------------- | ----------- | ------------------------------------------------------------------ |
| `voting-started`      | truth only  | that the day's voting has begun, before any nomination             |
| `nomination`          | truth only  | the nominee and who nominated, if anyone, before the vote opens    |
| `ballot`              | truth only  | a seat and its ballot, however secret ballots are                  |
| `voting-ended`        | truth only  | whether anyone was executed, and who was executed or chosen        |
| `votes-left-told`     | everyone    | how many votes a dead player has, when an ability changes it       |
| `own-votes-left`      | that player | the same, once ballots have been secret                            |
| `nomination-sent`     | who made it | who they nominated, with private nominations                       |
| `vote-required`       | the voter   | that they must vote yes, or for a player                           |
| `nominations-allowed` | the seat    | how many nominations it may make today, when abilities change that |

The vote's working state (the open vote, ballots, nominations made, dead votes spent) is kept in
truth facts named `vote-…`, which only truth viewers see.

**An execution** sets the seat's `alive` fact to false and announces it, with the `reveal` fact if
the settings name one. It's a death with the cause `execution`, so abilities can react to it or
stop it ([game-model section 2](game-model.md#2-the-ability-language)). A stopped execution still
counts as the day's execution: the seat was `executed` and stays alive.

**A vote that only announces** (`outcome: announce`) executes nobody. The vote that passes, or the
Narrator's `execute`, raises `chosen` with the seat, and a day with no result raises
`none-chosen`. Either ends the day's voting. The pack's phase plan leaves on them, and its abilities
hear them, as an approval vote, a vote on the winner or a removal written by the pack needs. The
seat's prompts ask whom to choose rather than whom to vote out. An ability's own execution is
still an execution.

**Exile** (`exile: true`) is a show of support beside the day's vote. Any seat, living or dead, or
the Narrator, may call for a living traveller's exile while no vote is open, even after the day's
execution. A **traveller** is a seat whose drop-in role the table was told: when the Narrator gives
a newcomer a drop-in role ([ADR 0034](../adr/0034-drop-in-roles.md)), everyone is told the role
(the public fact `drop-in-role`), and its side stays secret. Calling for anyone else's exile is
refused with `cant-be-exiled`, and only travellers are offered. The check reads only what the
table was told, never the truth, so the refusal says nothing about anyone's role. Exile isn't a
nomination and uses none up. Each traveller can be called for exile once a day, and a day may have
any number of exiles. Every seat at the table may support it, the dead too,
until each has answered or the Narrator, the host or a timer closes it; whoever hasn't answered
didn't support it. Support is always public, a dead player's support doesn't spend their one vote,
and nothing that weighs or changes ballots applies. It passes with support from at least half of
every seat at the table. The nominee then dies with the cause `exile`: abilities that prevent or
react to a death do, and those that react to an execution don't. They're announced as `exiled`
even if an ability saves them, and the day's voting goes on. On the table, an open exile shows
like a vote, with the rule `exile` and the support it needs.

**A vote that interrupts another phase,** such as an accusation in the middle of questioning
(game-coverage family 8), is a phase plan matter: an `interrupt` exit into a phase that runs this
module.

## 4. Weights, dead votes and abilities

- **Each ballot counts for its seat's weight,** a whole number with a default of 1. Abilities'
  statics answer the `vote-weight` query for a seat, and may read every ballot in the open vote
  (the `vote-ballot` fact), so a ballot can count only if another player's does. Without one, the
  seat's `vote-weight` truth fact says. Players don't see weights. Weighted totals appear when the
  vote closes. While it's open, running totals count each public ballot as one, so a hidden weight
  isn't given away early.
- **A weight may be zero or below.** A ballot that counts against takes from its side's total,
  which never falls below zero.
- **Abilities hear the day's voting:** `voting-started`, `nomination`, `ballot`, `vote-closed`,
  `executed`, `no-execution` and `voting-ended`. A nomination is heard before its vote opens.
- **An ability can execute at once.** A death with the cause `execution` that an ability causes is
  the day's execution if there hasn't been one. It ends any open vote uncounted, is announced as
  `executed`, and ends the day's voting. Other deaths leave the vote to go ahead. A nominee who
  dies at their nomination faces no vote, and the nomination doesn't count.
- **An ability can change a vote's result.** An intercept on `vote-closed` sees the totals, whether
  it passed and every ballot, even secret ones, and may rewrite the result. Cancelling it fails
  the vote.
- **An ability can grant nominations.** Statics answering the `nominations` query say how many a
  seat may make today. When that differs from the settings, the seat is told, and only that seat,
  so its screen offers the right number.
- **An ability can say who votes, and what passing takes.** As each vote opens, statics answering
  the `may-vote` query false, with a seat as its argument, leave that seat off the vote's voters,
  living or dead. Statics answering the `needed` query, with no arguments, set what that vote
  takes to pass, written as the `needed` setting is. Both are public, as a table would know them:
  the voters are listed when the vote opens, and so is what it needs when that isn't the
  settings'. With no answer, the settings decide, and nothing new is told. _Long Night_'s
  Hangman's mate uses both: while it lives, only it and the dead vote, and one vote is enough.
  Support for an exile is a show of hands, and neither applies to it.
- **Nominations can be private.** With `nominations: private`, only whoever makes a nomination, and
  the Narrator, hear of it (`nomination-sent`). Someone already nominated can be named again, and
  whoever names them isn't told, since a refusal would say so. `resolve` ends the day's nominations.
  Each nominee is then put to the vote once, in seat order, without saying who nominated them, until
  someone is executed or none are left. Abilities hear each nomination as its nominee's vote would
  open. If the day's voting resumes after its execution, those nominations go to the vote as they're
  made, still without a name.
- **An ability can make a seat vote.** As each vote opens, statics answering the `must-vote` query
  true, with a seat as its argument, or the seat fact of the same name, mean that seat's only ballot
  is a yes, or a player when choosing. Only that seat is told (`vote-required`). If the vote on a
  nominee closes before it has voted, its yes is cast for it, and the table sees that as it sees
  any ballot. A dead player with no vote left isn't made to cast one.
- **An ability can let a seat nominate again after the day's execution.** Statics answering the
  `nominations-after-execution` query, with a seat as its argument, are asked once, after the
  day's first execution. If any seat is answered with more than nothing, the day's voting goes
  on, counted afresh, for those seats' nominations alone. Everyone is told which seats may
  nominate (`voting-resumed`), and each of them how many times. The day's voting then ends at a
  second execution, once those nominations are spent and their votes closed, or when the
  Narrator ends it, with one `voting-ended`, and nobody is told there was no execution. A day
  that allows this leaves on `voting-ended` rather than `executed`, which a setup can arrange
  ([ADR 0038](../adr/0038-setups-replace-exits.md)). _Long Night_'s Hangman's mate uses it.
- **An ability can change who sees a day's ballots.** As each day's voting starts, statics
  answering the `ballots` query, which has no arguments, may name another kind of ballot: `open`,
  `hidden-until-close` or `secret`. It holds for the rest of that day, and everyone is told with
  `ballots-today`, so screens show and hide the right things. Players aren't told why. A
  malfunctioning ability's statics are switched off, so its day is as the settings say. With no
  answer, or the settings' own, nothing is told.
- **Dead players' votes** come from the `dead-votes` setting. With `once`, a yes on a nominee or a
  pick of a player spends it, and a no or an abstention doesn't. The table shows "Dead · 1 vote
  left" on each dead seat that still has it, in words
  ([game-model section 7a](game-model.md#7a-player-states-and-what-they-allow)). With secret
  ballots there are no such badges, because they'd show how someone voted, and from the first day
  an ability makes secret there are none either. A dead player who spent their vote on a secret
  day stays among the voters on later days, as under secret settings, so the voter list never
  gives it away. Their own ballot is recorded as spending the vote, so their screen offers only a
  ballot that won't count.
- **What abilities grant the dead** counts only with `dead-abilities: count`. A dead player whose
  abilities answer the `nominations` query may nominate that many times a day, and is told so. One
  whose abilities give its ballot a weight above nothing votes on every vote, whatever
  `dead-votes` says, and the ballot isn't spent. It can't be combined with secret ballots and
  `dead-votes: once`, where the seat's screen couldn't tell its ballot from a spent one.
- **Votes left** is one number for each dead player, the `votes-left` seat fact. Until something sets it,
  `dead-votes` decides: none, one, or no limit. Voting counts it down, and an ability may set it, to give
  a spent vote back, to give votes where the dead have none, or to take them away. Everyone is told when
  that happens (`votes-left-told`). Once ballots have been secret, only the player is (`own-votes-left`),
  since the number would show how they'd voted.

## 5. What each person sees

Each module describes itself for screens ([screen-format section 1](screen-format.md#1-the-view)).
For the vote, every screen's public `table` holds the vote in progress, or the phase's last one:

- who it's on and who nominated, or that it's a vote between players;
- who may vote, in order, and whose turn it is;
- who has voted, and how, when that's public;
- the running totals, or the final totals once it closes;
- what passing takes, and how many votes that is now;
- whether it's still open;
- who the day's execution would fall on, with `end-of-day`.

| Ballots              | Everyone, while it's open | Everyone, when it closes | The voter        | The Narrator |
| -------------------- | ------------------------- | ------------------------ | ---------------- | ------------ |
| `open`               | each ballot as it's cast  | every ballot and totals  | as everyone      | every ballot |
| `hidden-until-close` | who has voted             | every ballot and totals  | their own ballot | every ballot |
| `secret`             | who has voted             | totals only              | their own ballot | every ballot |

An exile's support is always public, as each seat gives it, whatever the ballots setting.

**Prompts** ([screen-format section 2](screen-format.md#2-prompts)):

| Prompt                   | Kind           | Label        | Asked or offered | Who                                                        |
| ------------------------ | -------------- | ------------ | ---------------- | ---------------------------------------------------------- |
| A ballot on a nominee    | `yes-no`       | `vote`       | Asked            | Each voter, on their turn in round order                   |
| A ballot between players | `choose-seats` | `vote`       | Asked            | Each voter                                                 |
| A nomination             | `choose-seats` | `nominate`   | Offered          | A living player with a nomination left                     |
| Close the vote           | `acknowledge`  | `close-vote` | Offered          | The Narrator                                               |
| Nominate                 | `choose-seats` | `nominate`   | Offered          | The Narrator, with no vote open                            |
| End the day's voting     | `acknowledge`  | `end-voting` | Offered          | The Narrator, with `kind: nominate`                        |
| Execute                  | `choose-seats` | `execute`    | Offered          | The Narrator, with no vote open                            |
| Call for exile           | `choose-seats` | `exile`      | Offered          | Any player and the Narrator, with `exile` and no vote open |
| Support an exile         | `yes-no`       | `support`    | Asked            | Every player at the table, until they answer               |

- **A host** may close a vote and end the day's voting too, in games the rules run.
- A ballot offers **passing** as "Abstain" or "Nobody" when `skip` is on, and shows the current
  answer, which can change when `change-votes` is on.
- **A nomination's choices** are the living players who can still be nominated today. A player who
  died earlier but hasn't been announced dead stays a choice, as every prompt does
  ([screen-format section 2](screen-format.md#2-prompts)).
- **The story log** has a line for each nomination, public ballot, close, execution and day with no
  execution, in the pack's or the standard library's wording.

## 6. At a real table

- **Hands up:** the Narrator goes round the circle and taps each raised hand. Each tap is the
  Narrator sending that seat's ballot, and the log records that the Narrator sent it. The module
  does the counting ([table.md section 7](table.md#7-in-person)).
- **On phones:** players vote on their own phones, and the Narrator sees each ballot arrive.
- **Mixed:** players without a phone raise their hands, and the Narrator enters those.
- **Secret ballots at a real table** need phones. Hands can't be secret.

## 7. Accessibility

[ADR 0005](../adr/0005-accessibility.md) applies in full. For votes:

- **Keyboard:** every prompt is a focusable control, and a vote's prompt takes focus when it's the
  player's turn (focus mode, [table.md section 5](table.md#5-the-table-screen)). Seats are chosen
  from the list as well as the circle, so nobody has to aim at a seat.
- **Screen readers:** the announcer always reads a vote opening, the player's own turn and ballot, the
  result and an execution. Unless the player turns it off, it also reads a running count, after every
  three ballots or a quarter of the voters, whichever is more. They can ask for every ballot too. The
  choice is under Settings, on their device, and the count says only what the table shows.
- **Never colour alone:** a ballot, a nominee, the leader and "1 vote left" all carry text and a
  shape or icon as well as colour.
- **Time:** a vote with a deadline warns before it closes, and the host or Narrator can extend it
  for a player who needs longer.

## 8. Against the Narrator-led baseline

How far the module covers each voting mechanic today. "Open" means section 9 had a choice about it,
which has been made and built since.

| Mechanic                                                                                        | Today                                                                                                                                                      |
| ----------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **V1** The baseline day                                                                         | Built, with the settings in section 1.                                                                                                                     |
| **V2** Named points in the day (after the first vote, after the first execution, day 3)         | Built. Abilities hear `voting-started`, `vote-closed`, `executed` and `voting-ended`, and the day number is public.                                        |
| **V3** Nomination triggers                                                                      | Built. Abilities hear `nomination` before the vote opens, and can execute at once.                                                                         |
| **V4** Nomination rights (twice a day, once a game, only the Narrator nominates)                | Partly. Abilities can grant or take away a seat's nominations, including after the day's execution. Limits on being nominated are the same for every seat. |
| **V5** Vote changes (weights, negative, required, borrowed, only the dead vote, secret tallies) | Weights, negative and conditional votes, who may vote, what passing takes and secret tallies are built. So are required votes. Borrowed votes aren't.      |
| **V6** Execution outcome changed (forced pass or fail, a substitute, one more day)              | Partly. An ability can stop an execution and force a vote's result. Substitutes aren't built.                                                              |
| **V7** An execution for breaking madness counts as the day's                                    | The Narrator's `execute` does this: it ends the day's voting.                                                                                              |
| **V8** Exile: a separate vote, the dead vote too, not an execution                              | Built. The `exile` setting: a show of support from half of every player, whose nominee dies but isn't executed.                                            |
| **V9** Counting failed nominations                                                              | Built. Every failed vote is a public `vote-closed` event, which abilities can count.                                                                       |
| **V10** Hidden nominations sent privately to the Narrator                                       | Built. The `nominations: private` setting: each nominee is put to the vote once the day's nominations end.                                                 |

Two smaller gaps, each a setting if a pack needs it:

- **Only living players can be nominated** today. Some games let a dead player be nominated and
  executed, which still counts as the day's execution.

## 9. Choices

The owner has decided all five. Each lists the options, what each costs, and what was decided.

### Choice 1: more ways to break a tie

Built. Before this, a tie spared everyone or picked at random. Folk groups often vote again between the tied, and
Narrator-led groups sometimes let the Narrator decide.

| Option                                                                                       | For                                           | Against                                                                    |
| -------------------------------------------------------------------------------------------- | --------------------------------------------- | -------------------------------------------------------------------------- |
| **A. Keep the two**                                                                          | Nothing to build                              | A common folk rule can only be played by the Narrator calling another vote |
| **B. Add `runoff`:** one more vote between the tied, then `no-one`                           | Matches how many groups play; still automatic | A vote within a vote; the second one needs its own deadline                |
| **C. Add `runoff` and `narrator`:** the Narrator picks among the tied, or nobody without one | Covers both styles                            | `narrator` means nothing in a game without one, so it needs a fallback     |

**Decided: C** (the owner, 2026-12-26), with `narrator` falling back to `no-one` in a game with no Narrator. The
Narrator's pick is an information decision like any other: logged, and shown in the reveal.

### Choice 2: changes an ability makes to one player's vote or nominations

Abilities change votes for one player: their vote counts triple or negative, they must vote, they
may nominate twice, nobody may nominate them, their nomination goes privately to the Narrator.

**Built for the Narrator-led conformance pack:** weights, conditions and extra nominations go
through the ability language rather than seat facts or script hooks. Statics answer the
`vote-weight` and `nominations` queries, and an intercept on `vote-closed` changes a result
(section 4). It's option B with the ability language as the hook, and refusals say no more than
before. "Must vote" is built the same way, and as a seat fact. "Can't be nominated" is a player
state ([ADR 0081](../adr/0081-player-states.md)). Hidden nominations are the `nominations: private` setting.

| Option                                                                                                         | For                                                                               | Against                                                                                  |
| -------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| **A. Seat facts, like `vote-weight`:** `nominations-left`, `can-be-nominated`, `must-vote`, and signed weights | Abilities already set truth facts; tested one at a time; screens need nothing new | Every new rule is a module change and a release                                          |
| **B. Script hooks:** the module asks the pack's rules before counting each ballot or accepting a nomination    | Any rule a pack can write                                                         | Harder to test and to explain on screen; a hook could leak hidden facts through refusals |
| **C. A setting for each variant**                                                                              | Simple for packs                                                                  | Settings apply to everyone, so they can't express "this player only"                     |

**Decided: A for counts and yes-or-no rules, B for conditions** (the owner, 2026-12-26). Signed weights, extra or
fewer nominations, "must vote" and "can't be nominated" become seat facts. A condition such as
"this vote counts only if another player voted yes" goes through a script hook, after the hook's
refusals are checked to say nothing a player couldn't already know. Hidden nominations (V10) are a
setting, since they change the vote for everyone.

### Choice 3: votes that don't execute

Exile (V8) removes a player without it being an execution, and the dead vote too. The game
families in [game-coverage.md](game-coverage.md) also need votes whose result is only an event: an
approval vote, an emergency meeting that may skip, a vote on the winner.

| Option                                                                                                                                | For                                                 | Against                                                                             |
| ------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------- | ----------------------------------------------------------------------------------- |
| **A. An `outcome` setting:** `execute` (the default), `remove` (the `removed` state, no death), or `announce` (only the result event) | One module for every vote; packs react to the event | The module grows; `announce` needs packs to handle the result themselves            |
| **B. A separate module** for each kind of vote                                                                                        | Each module stays small                             | Ballots, order and secrecy written more than once, and leak-tested more than once   |
| **C. Leave it to scripts**                                                                                                            | Nothing to build now                                | Every pack writes its own vote, which game-model's single module was meant to avoid |

**Decided: A, without `remove`.** One counted, leak-tested vote is worth more than smaller
modules. `execute` and `announce` are built, and so is exile (section 3). The owner dropped
`remove`: exile isn't an outcome of the day's vote but a call of its own on the same module,
which can happen beside the day's execution:

- **Anyone may call it,** living or dead, at any point in the vote phase. It isn't a nomination,
  and doesn't use one up. Each traveller can be called for exile once a day, and a day can have
  any number of exiles.
- **Only travellers can be exiled:** seats holding a drop-in role, which the table is told when the
  Narrator gives it, keeping only its side secret. Keeping the role secret would give it away via a
  refusal, and limiting exile to mid-game arrivals would hide what a traveller can do. A setting to
  exile
  anyone isn't built.
- **It's a show of support, not a vote.** Every player at the table may support it, dead or alive.
  A dead player's support doesn't spend their dead vote, and nothing that changes votes (weights,
  forced or negative ballots) applies.
- **It passes with support from at least half of every player at the table,** dead ones included.
- **The nominee dies, but isn't executed,** and stays in the game as a dead player. Abilities
  that prevent a death can save them, and those that react to a death do. Those that react to an
  execution don't, and the day's execution is still to come.

### Choice 4: where dead players' votes live

Game-model says votes held are a counter on a player state, set by the pack. The module has a
`dead-votes` setting instead, because player states aren't built.

| Option                                                                                                    | For                                                  | Against                                                          |
| --------------------------------------------------------------------------------------------------------- | ---------------------------------------------------- | ---------------------------------------------------------------- |
| **A. Keep the setting,** and have player states set it                                                    | Nothing changes for packs                            | Two places say how many votes a player holds                     |
| **B. A `votes-left` seat counter,** which `dead-votes` sets on death, and states and abilities can change | One number, which abilities can restore or take away | The setting becomes a shorthand, and the badge reads the counter |
| **C. Wait for player states,** then remove the setting                                                    | The cleanest end state                               | Packs written meanwhile break                                    |

**Decided: B** (the owner, 2026-12-26). It's what game-model asks for ("votes are counters"), it covers an ability
that hands a dead player their vote back, and packs that use `dead-votes` keep working.

### Choice 5: what a vote announces by default

A round vote at a table of fifteen is fifteen ballots. Announcing each one keeps a screen reader
user as informed as anyone looking, but can drown out the discussion.

| Option                                                                                                             | For                                       | Against                                                    |
| ------------------------------------------------------------------------------------------------------------------ | ----------------------------------------- | ---------------------------------------------------------- |
| **A. Everything:** each ballot, each turn, the result                                                              | Nobody misses anything                    | Long, and hard to talk over                                |
| **B. The essentials:** the vote opening, your own turn, the result and an execution; each ballot at a higher level | Quieter; the table and list hold the rest | A user has to ask for the running count                    |
| **C. The essentials plus a running count** every few ballots ("4 yes so far, 7 needed")                            | Keeps the tension of a round vote         | Needs a rule for how often, and the count must stay public |

**Decided: C** (the owner, 2026-12-26) as the default, with each ballot one level up and "essentials only" one level
down. The running count says only what the table already shows.

## Testing

What the module's tests prove, in `crates/hushfire-stdlib/tests/vote.rs` and `tests/screens.rs`:

- **Every setting** behaves as described, alone and in the combinations a pack can compile.
- **Visibility:** each event's audience is checked, including that a hidden or secret ballot
  reaches only its voter and truth viewers, with `insta` snapshots of the projections.
- **Counting:** passing, ties and weights are pure functions with their own unit tests.
- **Prompts:** every prompt a voter is offered can be answered, and a ballot out of turn or after
  the vote closed is refused.
- **Executions** set off abilities, and an ability that stops one leaves the day's voting over.

Each open choice, once decided, adds its own tests, including visibility tests for any new event.

## Next steps

1. Done (`AUT7`): build what section 9 decides, one pull request each, starting with any the Narrator-led conformance
   pack needs ([game-coverage.md](game-coverage.md)).
2. Add a vote to the scenario files ([testing.md](testing.md)) for each style, so both are played
   end to end.
