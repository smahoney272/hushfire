# The dead at night, and two Narrators

Status: **accepted.** [ADR 0040](../adr/0040-shown-alive-and-hidden-deaths.md) and
[ADR 0041](../adr/0041-two-narrators-as-a-game-rule.md) record these decisions. Both are built.

This note scopes three Narrator-led mechanics:

| Mechanic | What it is                                                      | Item |
| -------- | --------------------------------------------------------------- | ---- |
| N2       | Dead players woken to act, or acting when they learn they died. | E8   |
| R6       | Hidden deaths: dead players shown to everyone as alive.         | E8   |
| G4       | Two Narrators with fixed truth roles, one truthful, one lying.  | E12  |

Neither _Low Tide_ nor _Long Night_ needs them, so each needs new conformance content in Fenlight
(section 6). It's written for contributors. Read it with
[game-model.md](game-model.md#4-truth-appearance-and-knowledge) (truth, appearance and knowledge,
and information decisions) and [engine.md](engine.md#7-disconnects-pauses-and-handover)
(co-Narrators).

## At a glance

- **Part of N2 already runs.** A seat killed earlier tonight still wakes and acts. What's missing
  is waking a seat whose death is already public, and a one-time action when a seat learns it
  died.
- **Hidden deaths are the hard part.** Today every module decides public things, such as who may
  vote, what passing a vote takes and which actions are offered, from the truth. A hidden death
  would leak through each of them. E8 splits "alive" from "shown alive" everywhere a module talks
  to the table, which hardens invariant 1 whether or not a game hides deaths.
- **E12 is not co-Narrators.** Co-Narrators (`RUN2`) are several people running one game together.
  E12 is a rule of the game: two Narrators with fixed truth roles, one of whom always lies.
  Section 4 recommends building it first as a game rule that one Narrator runs, with the lying
  Narrator's answers forced false through the existing malfunction path, and letting two people
  share it once co-Narrators exist.
- **Suggested split:** E8 in six pull requests, E12 in four, plus one more for two people once
  `RUN2` is built (sections 3 and 5).

## 1. What's already built

- **Seats killed earlier the same night** still wake and choose, because their death isn't public
  yet. A night step's `killed-earlier` setting (`acts`, the default, or `stops`) says whether its
  ability still runs. This is how _Low Tide_'s Lanternkeeper takes its last look
  (`crates/hushfire-stdlib/src/night/settings.rs`).
- **Abilities can work while dead** with the ability flag `dead-ok`. The language honours it, but
  the night order never wakes a seat whose death is public, and day actions offer nothing to a
  dead seat and refuse its commands with `dead`.
- **The vote counts what abilities grant the dead** with `dead-abilities: count`, as _Long Night_'s
  Tollbearer needs.
- **The table on every screen is built from the public projection,** so a seat that nobody was
  told is dead already shows as alive there.
- **The Narrator's board already tells truth from what's announced.** Its player list compares the
  truth's `alive` with the public table and says so in words: "Dead, not announced yet" or
  "Alive, not announced yet" (`apps/web/src/board/Players.tsx`). The online room's Narrator uses
  the same board.
- **Night targets are checked against public facts only.** Refusing a seat killed tonight would
  tell the chooser about the death, so the night accepts the choice and nothing comes of it. The
  screen format's tests already promise that a hidden death never changes the choices offered
  ([screen-format.md, testing](screen-format.md#testing)).
- **Information decisions have a "must be false" type,** and a malfunctioning ability's result is
  replaced by the Narrator or a policy
  ([game-model.md section 5](game-model.md#5-information-decisions)). E12 can reuse this.

## 2. E8: what it covers

### 2a. Dead seats woken to act

A seat whose death is public is woken in its role's step when the step's ability has `dead-ok`.
Other dead seats stay asleep, as today. The same goes for day actions: a dead seat is offered, and
may use, the day actions whose abilities have `dead-ok`.

Waking follows the ability's flag rather than a new step setting, because `dead-ok` already means
"the holder may use this while dead". No step in _Low Tide_ or _Long Night_ has a `dead-ok`
ability today, so neither script changes.

### 2b. Acting on learning of one's death

Some abilities fire when their holder **learns** they died, not when they die: at dawn when the
night's deaths are announced, or at an execution. The holder then names someone aloud, and
something happens to that player, at once or overnight.

- A new event, `death-told`, is raised when a seat's death becomes public, by whichever module
  releases it (the night at its release point, the vote at an execution, a Narrator correction).
  Abilities trigger on it like any other event.
- The newly dead seat is offered a one-time day action, with `dead-ok` and one use, through the
  day-actions module. A public action is announced, as public day actions are today.

`death-told` is separate from `death` because the two differ: a death at night is told at dawn,
and a hidden death (2c) isn't told until it's revealed.

### 2c. Hidden deaths

An ability can kill a seat **without the table being told.** Everyone, the victim included (see
choice E8-1), goes on seeing the seat as alive. The Narrator sees that it's dead, and why. A
later effect, the Narrator, or the end of the game reveals it.

What it takes:

- **A hidden kill** in the ability language: `kill` gains `hidden: true`. The truth records the
  death and its cause as usual, but no module publishes it. The night's `reveal` setting skips it.
- **"Shown alive" beside "alive".** Each module that tells the table something, or refuses or
  offers something to a seat, decides from what's public, and each rule decides from the truth.
  Today these places read the truth's `alive` (`is_alive` and `living` in
  `crates/hushfire-stdlib/src/day/mod.rs`):
  - the night order: who wakes, and the padding that wakes idle seats;
  - day actions: what's offered, and the `dead` refusal;
  - the vote: who may nominate, be nominated and vote, whose ballots are spent, and "more than
    half of the living", whose number is public;
  - secret choices (`choices`): who may be asked;
  - end checks, which count the living (choice E8-2 decides which count).

  The rule for a hidden-dead seat is the one the night already follows for a seat killed tonight:
  **accept, and let nothing come of it.** A refusal or a missing option would tell someone.

- **Revealing a hidden death:** an effect, `reveal-deaths`, announces some or all of them, and the
  Narrator can reveal one from the corrections (choice E8-3). Revealing raises `death-told`.
- **The Narrator's view** already says "Dead, not announced yet" for a hidden-dead seat. It should
  say "Dead, hidden from the table" instead, so the Narrator doesn't announce it by mistake at
  dawn. The hidden kill leaves a truth fact on the seat, which the Narrator's view already carries,
  so this is wording on the board, not a screen-format change.
- **The end-of-game reveal** shows when each hidden death happened and when, if ever, it was told.

### 2d. Not in E8

- **Player states as packs define them** (`RUN1`,
  [game-model.md section 7a](game-model.md#7a-player-states-and-what-they-allow)). E8's "shown
  alive" is the visibility capability of one state, built narrowly. `RUN1` generalises it later,
  and E8 shouldn't pre-build that.
- **Registering dead while alive** (R4) is appearance, not knowledge, and runs already.
- **A spectator's delayed truth view** shows hidden deaths once the delay has passed, as it shows
  any truth. That needs no change.

## 3. E8: open choices

### Choice E8-1: what the victim of a hidden death knows and does

| Option                                                                                                                                                                                 | For                                                                                                                                                     | Against                                                                                      |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| **A. Not told.** The seat plays on as if alive: woken and prompted as before, with its ability malfunctioning, as a seat with a false belief is. Its votes and nominations count.      | Nothing can leak, not even through the victim's own face at a real table. Reuses malfunction, so the Narrator gives its false results as they do today. | The victim may make plans on false information. Some groups will find that harsh.            |
| **B. Told privately.** The seat learns it's dead and must act alive in public. It's still woken, so that nobody sees it skipped, but its ability does nothing. Its public votes count. | Matches groups who prefer dead players to know.                                                                                                         | Relies on the player's poker face. At a real table, being told at night is a tell in itself. |
| **C. A setting on the hidden kill,** `victim: not-told \| told`, default A                                                                                                             | Covers both groups. B is a small addition once A works.                                                                                                 | One more thing to test: each setting gets its own visibility tests.                          |

**Decided (2026-12-20):** **C, default A**, as recommended. Build A first, and add `told` in the
same pull request only if it's cheap. In either case the vote has to count a hidden-dead seat's
public votes: a vote that didn't count would show in the tally.

### Choice E8-2: what end checks count

End checks count the living ("two left", "no wisps left").

| Option                                       | For                                                                                        | Against                                                                                           |
| -------------------------------------------- | ------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------- |
| **A. The truth**                             | The game is decided by what's true, as every other rule is. The reveal shows why it ended. | A game can end while the table thinks three are still alive. That's a surprise, if a fair one.    |
| **B. Who's shown alive**                     | No surprise ending.                                                                        | The game can carry on after one side has truly won, and a hidden death keeps a dead wisp "alive". |
| **C. A setting on the end check,** default A | Pack authors choose.                                                                       | Few packs will need B, and it's another setting to explain.                                       |

**Decided (2026-12-20):** **A**, as recommended. Hidden deaths are meant to mislead the table, not
the rules.

### Choice E8-3: who can reveal a hidden death

| Option                                                                     | For                                                | Against                                                                           |
| -------------------------------------------------------------------------- | -------------------------------------------------- | --------------------------------------------------------------------------------- |
| **A. Only abilities** (`reveal-deaths`), and the end of the game           | The rules stay in charge, so automated games work. | A Narrator who hid a death by mistake has only a rewind.                          |
| **B. Abilities, and the Narrator** from the corrections, as a public event | Covers mistakes and house rules. Logged and shown. | A Narrator could reveal one by accident, so it needs a confirm step on the board. |

**Decided (2026-12-20):** **B**, as recommended, with any hidden deaths still unrevealed shown at
the end of the game. It's a correction like the others, logged and shown in the reveal.

### Settled without a choice

- **A hidden-dead seat can be nominated and executed.** Anything else would tell the table. The
  execution is announced as usual, the truth keeps the first death, and the reveal shows both.
  Abilities that hear the execution decide from the truth, so a dead holder's abilities still
  don't work.
- **Waking follows `dead-ok`** (section 2a), not a new step setting.

## 4. E12: what it covers

The game has **two Narrators with fixed truth roles:** one always gives true answers, the other
always gives false ones. Players choose whom to ask, and the two may swap roles once.

This is different from **co-Narrators** in `RUN2`
([engine.md section 7](engine.md#7-disconnects-pauses-and-handover)), which are several people
with the full view running one game, the first confirmation winning and a lead holding rewind
and settings. Co-Narrators came later ([ADR 0068](../adr/0068-co-narrators-and-handover.md)). Either way the two Narrators are
a **game rule**, a game modifier in the sense of
[game-model.md section 7](game-model.md#7-special-cases): it changes how information reaches
every player, it's listed on the setup screen with its rules text, and it can be played with one
person voicing both Narrators or with two people.

What it takes, with the recommended options:

- **A choice of Narrator for each seat**, made at the time choice E12-2 settles. The choice is a
  fact on the seat.
- **The lying Narrator's answers are false.** A seat that asked the lying Narrator has its
  information results replaced through the malfunction path, with a cause of its own, so the
  Narrator picks among false answers ("must be false"), or a policy does without a Narrator.
  Answers the Narrator gives aloud are recorded with the Narrator's tools (E7), as they are today.
- **The swap,** once a game, by the Narrator's command, announced or not as choice E12-3 settles.
- **The table shows the rule:** each Narrator's label ("Truthful", "Lying", or "Narrator 1 and 2"
  after a secret swap) in words, and each seat's choice if it's public.
- **Two people,** later: once co-Narrators exist, each Narrator can be a person, and a seat's
  questions go to the Narrator it chose.

A likely gap to confirm when building: the night order wakes roles, not every seat. A choice that
every seat makes needs either a game-held ability the night runs for every seat, or a day action
every seat is offered. The first pull request settles which.

**Settled when building (2026-12-21):** neither. The rule is a standard module, `narrators`,
that offers every seat the choice as a prompt it can change throughout the phases the game puts
the module in, and keeps a Narrator-only `lied-to` fact on each seat that asks the liar. The
ability language makes what such a seat's abilities `tell` false through the malfunction path.
[ADR 0041](../adr/0041-two-narrators-as-a-game-rule.md) records it.

## 5. E12: open choices

### Choice E12-1: who the two Narrators are

| Option                                                                                                                | For                                                                               | Against                                                              |
| --------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------- | -------------------------------------------------------------------- |
| **A. Two people now,** each with Narrator powers. Needs co-Narrators (`RUN2`) first.                                  | The full experience: players physically ask a person.                             | Waits on `RUN2`, a large item, for a mechanic no script needs yet.   |
| **B. A game rule one Narrator runs,** the app enforcing that the lying Narrator's answers are false; two people later | Small, and reuses malfunction and Narrator choices. Works in automated games too. | One person voicing both is less theatrical until co-Narrators exist. |
| **C. Record only:** the Narrator keeps track with notes and answers by hand                                           | Nothing to build.                                                                 | Nothing checks that the liar lied, and nothing reaches the reveal.   |

**Decided (2026-12-20):** **B**, as recommended, with two people added as a small pull request after
`RUN2`.

### Choice E12-2: what goes through the chosen Narrator, and when a seat chooses

| Option                                                                                                     | For                                                                                    | Against                                                                                    |
| ---------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| **A. Every information result** the seat gets that night, chosen **each night** before it wakes, in public | Simple to explain. Choosing in public matches a real table, where you walk to someone. | A seat that picks the liar learns nothing true that night.                                 |
| **B. Every information result, chosen once** at the start                                                  | Least to build and test.                                                               | No decision after night one, so little deduction.                                          |
| **C. Only answers given aloud** (statements, visits by day), chosen each time                              | Closest to "asking" someone a question.                                                | Those answers are already the Narrator's own and recorded by hand, so the app adds little. |

**Decided (2026-12-20):** **A**, as recommended. Whether the choice is public could be a setting
later, if a group asks.

### Choice E12-3: the swap

| Option                                                                                  | For                                   | Against                                                        |
| --------------------------------------------------------------------------------------- | ------------------------------------- | -------------------------------------------------------------- |
| **A. Announced:** "The Narrators have swapped."                                         | Everyone knows where they stand.      | Players just switch whom they ask, so the swap changes little. |
| **B. Secret:** only the Narrators know; the labels become "Narrator 1" and "Narrator 2" | Turns trust into something to deduce. | Harsh on players who relied on one side.                       |
| **C. A setting on the rule,** default B                                                 | Groups choose.                        | One more setting, with visibility tests for each.              |

**Decided (2026-12-20):** **C, default B**, as recommended. The research note records only that the
two "may swap once", so groups that play it announced can change the setting.

## 6. Conformance content in Fenlight

Every mechanic gets a conformance test, and Fenlight is where they live. Neither script uses E8
or E12, and changing either script would break its match with its reference script.

**Recommendation: a third, small Fenlight setup** with its own new characters, each combining
units from at least two reference characters, as Fenlight's do. As mechanics, not names:

- a warden whose ability works while dead and wakes at night (2a);
- a wanderer that, on learning of its death, names a living player aloud, who then dies if they're
  on a given side (2b);
- a thrall whose kills are hidden, and who can reveal them all, once (2c);
- the two Narrators as a game rule, like _Long Night_'s Tidemark (section 4).

Names, wording and matching tables follow `CONTENT_POLICY.md`, and the matching table goes in
research note 08, the only place that relates Fenlight to its references.

**Coordination.** Fenlight is being changed in parallel. The content pull requests land after
that work merges, add only new files where they can, and touch the shared files (`pack.yaml`'s
night order, `i18n/en.ftl`, the pack version and its release record in `content/releases`) in as
small a change as possible, rebased just before merging.

## 7. Dependencies

| Needs                            | E8  | E12                     | Status                         |
| -------------------------------- | --- | ----------------------- | ------------------------------ |
| E1 Narrator choices, malfunction | ✓   | ✓                       | Built                          |
| E2 day actions                   | ✓   | Maybe (section 4's gap) | Built                          |
| E7 Narrator tools                |     | ✓                       | Built                          |
| E11 rules shown to the table     |     | ✓                       | Built                          |
| Screen format                    | ✓   | ✓                       | Built; no new field expected   |
| `RUN1` player states             |     |                         | Not needed; E8 builds narrowly |
| `RUN2` co-Narrators              |     | Only for two people     | Built since                    |
| Fenlight work in progress        | ✓   | ✓                       | Content lands after it         |

E8 and E12 don't depend on each other and can run in parallel, but both end in a Fenlight content
pull request, so those two merge one at a time.

## 8. Suggested pull requests

Each is one concern, with tests first, and merges once every check is green and the owner has
given the OK.

**E8**

1. ~~ADR: shown alive and hidden deaths.~~ Done:
   [ADR 0040](../adr/0040-shown-alive-and-hidden-deaths.md).
2. ~~**The dead at night and by day** (2a, 2b).~~ Done: the night wakes a publicly dead seat for
   a step whose abilities have `dead-ok`, and runs only those; day actions offer and allow a dead
   seat its `dead-ok` actions; and `death-told`, a language event added in its own change first,
   is raised wherever a death is told: the night's release, the vote's execution and exile, day
   actions, secret choices and the last shot. A Narrator's correction raises it too, since step
   4b.
3. ~~**Shown alive everywhere.**~~ Done: the vote (nominating, being nominated, voting, spent
   dead votes and the number "more than half of the living" needs), exile, day actions' offers and
   `dead` refusal, and the last shot decide from who is shown alive. The night already did, and
   secret choices offer the public table. End checks still count the truth (E8-2). A property
   test plays generated votes in two games that differ only in a death nobody was told of, and
   checks that every step is accepted or refused alike and every seat sees the same.
4. **Hidden deaths:** `kill` with `hidden`, `reveal-deaths`, the Narrator's reveal, end checks and
   the reveal at game end. Visibility tests for the victim, the table and the Narrator.
   (Medium) In two parts:
   - ~~**4a. Hidden kills.**~~ Done: `kill` with `hidden` and `victim`, `reveal-deaths`, an
     execution revealing a hidden death, the victim's malfunction or private telling, and the end
     of the game announcing any still hidden. The end-of-game reveal says when each happened and when it was told.
   - ~~**4b. The Narrator's reveal.**~~ Done, through
     [ADR 0042](../adr/0042-modules-hear-each-other.md): modules hear each other's events and the
     Narrator's corrections (chosen over refreshing offers when a phase resumes). The Narrator
     reveals a hidden death by clearing its `hidden-death` fact, and the first module in the phase
     that runs abilities announces it and raises `death-told`, as
     it does for a death the Narrator announces by hand. Day actions refresh offers on hearing
     anything, so a seat executed mid-day is offered its `dead-ok` actions at once. The board's
     confirm step is step 5.
5. ~~**Screens:** the board's wording for a hidden death and its reveal from the corrections, with a
   confirm step and `axe-core` checks. (Small)~~ Done: the board's new `reveal-death` correction
   clears the seat's `hidden-death` fact, and the Narrator confirms first.
6. ~~**Fenlight content:** the three characters, the setup's scenarios and the pack release.~~
   Done: _Mistfall_, Fenlight 0.8.0, with the Vigil-keeper, the Mudlark and the Mist-weaver, and
   a scenario for each in `crates/hushfire-scenario/games/mistfall/scenarios/`. Done before step
   5, so the board has a game with hidden deaths to show.

**E12**

1. ~~ADR: two Narrators as a game rule.~~ Done:
   [ADR 0041](../adr/0041-two-narrators-as-a-game-rule.md).
2. ~~**The rule in the standard library:** each seat's choice, the lying Narrator's answers forced
   false through malfunction, and the swap. Visibility tests for the choice, the answers and a
   secret swap. (Medium)~~ Done: the `narrators` module and the language's `lied-to` fact.
3. ~~**Screens:** the Narrators' labels and the choice prompt, on the board and online, with
   `axe-core` checks. (Small to medium)~~ Done: the board's **Two Narrators** section shows whom
   each player asks and who lies to them, switches a player, and swaps the two after a confirm
   step. Players choose with the module's prompt on their phones.
4. ~~**Fenlight content:** the rule on the new setup, with scenarios. (Small)~~ Done: _Mistfall_
   plays the rule from Fenlight 0.9.0, with two scenarios in
   `crates/hushfire-scenario/games/mistfall/scenarios/`. Done before step 3, so the screens have a
   game with two Narrators to show.
5. ~~Each Narrator as a person, and questions marked for the one chosen.~~ Done (`REV15`, [ADR 0184](../adr/0184-two-people-as-the-two-narrators.md)).
   (Small)

## 9. Hidden-information risks, and the ADRs

Each risk gets a visibility test in the pull request that could cause it.

| Risk                                                                                                 | Where                      | Guard                                                                                     |
| ---------------------------------------------------------------------------------------------------- | -------------------------- | ----------------------------------------------------------------------------------------- |
| A refusal (`dead`) or a missing option tells a seat that someone, or they themselves, is hidden-dead | Day actions, vote, choices | Decide from public facts; accept, and let nothing come of it                              |
| "More than half of the living" shows a number the table can check                                    | Vote                       | Count who's shown alive                                                                   |
| A hidden-dead seat skipped at night, or its phone not padded                                         | Night order                | Wake and pad it as a living seat (E8-1 A or B)                                            |
| The night's `reveal` or the dawn story names a hidden death                                          | Night, story lines         | The hidden kill is never released; property test over generated games                     |
| A rule on `death-told` fires for a hidden death, and its public effect gives it away                 | Language, abilities        | `death-told` is raised only when a death is told                                          |
| The Narrator announces a hidden death aloud by mistake at a real table                               | Board                      | "Dead, hidden from the table" in words, and a confirm on the reveal                       |
| An end check ending the game reveals a hidden death                                                  | End check                  | Accepted (E8-2 A): the game is over and the reveal shows everything                       |
| A secret swap shows in the table, a label or a prompt                                                | E12 rule, screens          | The swap is a Narrator-only fact; the labels change to neutral ones at the start          |
| A false answer from the lying Narrator is told apart from a true one by its form or timing           | E12 rule                   | Same prompt, same release point; the answer replaces the result as malfunction does today |

The two ADRs record the decisions:

- [ADR 0040](../adr/0040-shown-alive-and-hidden-deaths.md), shown alive and hidden deaths: modules
  decide whatever reaches the table, or refuses or offers something to a seat, from public facts,
  and rules from the truth. A hidden kill isn't released until an effect, the Narrator or the end
  of the game reveals it.
- [ADR 0041](../adr/0041-two-narrators-as-a-game-rule.md), two Narrators as a game rule: each
  seat's choice, the lying Narrator's answers forced false through malfunction, the swap, and two
  people only once co-Narrators exist.
