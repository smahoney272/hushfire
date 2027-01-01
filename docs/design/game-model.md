# Game model

This section describes how a game is told to the engine: what a game pack contains, how roles and
abilities are written, how the engine keeps truth apart from what players are shown, where scripts
fit, and how packs are versioned. It's written for contributors. Pack authors have their own guide,
[docs/pack-authors](../pack-authors/README.md).

Read it with [game-coverage.md](game-coverage.md) (the game families we design for) and
[pattern-coverage.md](pattern-coverage.md) (the 140 ability patterns and 14 hard interactions
tested against the engine).

## At a glance

- The engine core is a **generic toolkit**. A **standard library** of tested modules (day and
  night, nominate-and-vote, night order, leader rotation and so on) sits on top, and packs
  compose them.
- Abilities are written in a **small ability language** of triggers, targets, conditions and
  effects. The catalog's patterns are named presets over it. Every ability provably finishes.
- Anything the language can't express goes into a **sandboxed Rhai script**, which calls the same
  parts. Popular scripted mechanics get promoted into the library.
- The engine keeps **three layers**: the truth, how things appear to abilities, and what each
  player knows. A player's screen is built only from what they know.
- Information decisions are **Narrator judgement first**. Automation uses named, labelled
  policies, and both the true answer and the shown answer are recorded for the end-of-game
  reveal.
- **Automation settings are layered:** the pack sets defaults and limits, the setup adjusts them,
  and the Narrator can change them live.
- Packs are **YAML compiled to canonical JSON**. Games are pinned to the exact pack they started
  with.
- **Builders** let non-programmers do most of this without writing code.

## Terms

| Term                 | Meaning                                                                                                                                                                                             |
| -------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Pack**             | A versioned bundle of game content: roles, setups, modifiers, interaction rules, translations and art.                                                                                              |
| **Setup**            | A playable configuration built from packs: which roles, how many players, timers and automation settings. Narrators make these in the app.                                                          |
| **Role**             | What a player is dealt: a team, abilities, and rules text.                                                                                                                                          |
| **Ability**          | One thing a role can do, written in the ability language or as a script.                                                                                                                            |
| **Part**             | One building block of the ability language: a trigger, a target, a condition, a value or an effect.                                                                                                 |
| **Pattern** (preset) | A named, reusable shape of ability, such as `learn-count`, that expands to parts.                                                                                                                   |
| **Module**           | A standard library component that runs a whole mechanic, such as nominate-and-vote or night order.                                                                                                  |
| **Narrator**         | The human running the game, where there is one. Called the facilitator in engine code. "Narrator" is the default name; packs and instances can rename it (for example "Moderator" in a Mafia pack). |
| **Host**             | The person who sets up and manages a game that has no Narrator. Sees only what a player in their seat would see. Renameable like the Narrator.                                                      |
| **Decision**         | A point where someone or something must choose: a player picks a target, the Narrator picks false information, the seeded random source rolls.                                                      |
| **Policy**           | The rule that makes a decision when no person does.                                                                                                                                                 |
| **Interaction rule** | A patch to how specific roles work when they're in the same game.                                                                                                                                   |
| **Drop-in role**     | A role for a player who joins after the game starts or leaves before it ends.                                                                                                                       |
| **Game modifier**    | A rule change that applies to the whole game rather than to one player.                                                                                                                             |

## 1. Core and standard library

The **core** (Rust, in `hushfire-engine`) knows nothing about social deduction. It provides
generic pieces:

- seats, and unowned slots such as a deck's top or the centre;
- cards, decks, hands and zones;
- counters, tracks and persistent markers;
- phases and timers;
- votes;
- channels;
- hidden information, with the three layers in section 4;
- the event log and seeded randomness.

The **standard library** builds tested modules from those pieces:

- day/night cycle;
- nominate-and-vote, trials and polls;
- night order and priority tiers;
- leader rotation;
- team proposals;
- secret contributions with an aggregate reveal;
- claims and challenge windows;
- staged dealing;
- end checks;
- the ability presets.

A pack picks the modules it needs, configures them and adds its roles. Because every pack that
uses nominate-and-vote uses the same module, the Narrator tools, accessibility announcements
and UI work the same everywhere. How the vote works, and what it doesn't cover yet, is in
[voting.md](voting.md).

Following the mapping's recommendation, decks, counters, markers, channels and the knowledge
model sit in the core with their own language parts. Elections, proposals, challenge windows,
staged dealing, trials, polls and timers are modules that abilities reach through events and
calls. Secret contributions could be written in the language, but they ship as one tested module,
because their anonymity guarantee needs a single implementation.

How the pieces fit together ([ADR 0008](../adr/0008-core-modules-and-packs.md)):

- **Modules are Rust code** in their own crate, `hushfire-stdlib`, shipped with the engine under
  the same Apache-2.0 licence. A new module needs a release. Until then a pack can script the
  mechanic (section 3).
- **Modules stay separate.** A module publishes events, queries and calls, and that's the only way
  anything else reaches it. No module uses another's internals.
- **A pack describes its flow as a phase plan:** data that lists its phases in order, the modules
  that run in each and their settings, what repeats and until when, and what can interrupt. Day
  and night, elections, missions and one-night games all use the same plan format.
- **Plans are checked on install.** Every phase must have a way to end, so a game can't get stuck,
  and every module, setting and event a plan names must exist.

## 2. The ability language

Every ability is built from four kinds of part, each implemented once in Rust:

- **Triggers:** when it happens ("each night", "when you die", "when nominated", any game event).
- **Targets:** who or what it applies to ("choose 2 players", "your living neighbours").
- **Conditions:** "if they voted yes today", "if you're the only one left".
- **Effects:** what it does ("tell", "kill", "mark", "grant a vote", "swap roles").

Value expressions (counts, distances, comparisons) and a few structural constructs (sequence,
branch, choice, "for each", variables, delays, use limits, ordering hints, interaction-rule
patches) tie them together. A pattern such as `learn-count` is a named preset that expands to
parts. It's shorthand, not separate code.

An example: _each night, learn how many of your living neighbours are on the hidden team._

```yaml
# the shape; the exact syntax is in ADR 0020
trigger: each-night
effect:
  tell:
    count: { of: neighbours, where: [alive, { team: hidden }] }
  decision: may-be-false # see section 5
```

**Flexible, but provably finite.**

- Parts nest freely, so a count can sit inside a condition inside an effect.
- Abilities can run effects in sequence, branch, and offer choices.
- "For each" is allowed over players, seats, cards or log entries, because those are always
  finite.
- Markers and counters let abilities chain across nights and between roles.
- Packs can define their own events as triggers.

Open-ended loops and recursion are left out, so every ability finishes. That guarantee is what
lets the rule builder's output go live without review (section 3).

**Coverage.** The language has 43 parts and 12 constructs. On paper it maps all 140 patterns: 130
cleanly, 10 awkwardly, and none needing a script. Thirty of the clean ones depend on a module
offering the right hook, and seven
need a human Narrator to mean anything. The ratings are a draft until code exists (see
[Next steps](#next-steps)).

**Version 1** ([ADR 0007](../adr/0007-ability-language.md)) is the mapping's 43 parts and 12
constructs, plus five additions that turn 8 of the 10 awkward patterns clean:

- **Remembered decisions:** a decision such as "registers as good" holds for a stated scope (one
  look, one resolution, a phase or the game).
- **Roles that arrive mid-game:** each role says whether its setup and first-night steps still
  happen.
- **Borrowed abilities:** a copied ability knows its new holder, team and category.
- **Declared signature:** every ability states its targets and how it behaves when borrowed or
  doubled, so others can redirect, block or double it.
- **Falsifiers:** each kind of fact defines its valid wrong answers.

It **froze after the spike** (Next steps 1, now built), once what the spike broke had been fixed.
Changing the language now needs an ADR. Roles aren't written in bulk until it's frozen. The first
such change, an amendment to ADR 0007, adds **`judge`**: the Narrator carries out what an
ability's words say, which is how a Narrator-judged ability is written (section 3).

**Chain reactions.** Each ability finishes on its own, but abilities can set each other off. The
engine stops a chain at a fixed, deterministic limit and logs it. The Narrator then decides what
happens. In a game without a Narrator, everything that has already happened stands and the game
carries on. Players aren't told during the game, because that could reveal roles. The Narrator sees it in the story. The reveal says that it happened.

## 3. Extending: four levels, and builders

Each level is used only when the one before can't do the job.

| Level                               | Example                                                | Who               | Reaches players                       |
| ----------------------------------- | ------------------------------------------------------ | ----------------- | ------------------------------------- |
| 1. Settings on a pattern            | A new information role using `learn-count`             | Anyone            | Live in their space at once           |
| 2. Script using library hooks       | Reversing the vote order on some days                  | Homebrewers       | After review, or by trusted publisher |
| 3. Script built from the toolkit    | A bidding phase, or a whole new game structure         | Pack authors      | After review, or by trusted publisher |
| 4. Rust code in the library or core | Promoting a mechanic that several packs keep scripting | Contributors (PR) | In a release                          |

Who may publish what is decision 6 in the [design overview](README.md#decisions-so-far): spaces
create setups and data-only homebrew themselves, and scripted or instance-wide packs need operator
review unless the author is a trusted publisher.

**Scripts** use [Rhai](https://rhai.rs) ([ADR 0018](../adr/0018-pack-scripting-language.md)). A
trial wrote the same hard cases (a vote-order twist, a bidding phase, a misinformation case) in
Rhai and Starlark. Rhai stopped every hostile script and added a quarter of Starlark's download,
and our own error layer makes up for its plainer messages.

- A script is a calculation ([ADR 0105](../adr/0105-scripts-calculate.md)). The ability gives it values and uses its answer, so protection, misinformation,
  visibility, logging and Narrator prompts apply to scripted roles too.
- Scripts can't read the game, the clock or the network, and have no randomness. An ability picks at random from what a script answers.
- Hard limits on operations and memory apply. A script that fails is logged for the Narrator, and the game carries on.
- Only servers run them. The engine for phones leaves them out, to stay small enough to keep offline.
- Scripts live in packs only, never typed into a live game, and are versioned with their pack.

**Builders for non-programmers** all edit the same structured data, or generate the same
sandboxed scripts. None of them is a new security boundary.

| Stage          | Builder                                                                                                        | Review                             |
| -------------- | -------------------------------------------------------------------------------------------------------------- | ---------------------------------- |
| Milestone 1    | **Narrator-judged ability**: written in plain words, resolved by a Narrator prompt                             | None; Narrator-led games only      |
| Milestone 2    | **Form builder**: pick a pattern, fill in its settings                                                         | None (level 1)                     |
| Milestone 3    | **Rule builder**: "When … if … then …" from a bounded vocabulary ([ADR 0147](../adr/0147-the-rule-builder.md)) | None: its output provably finishes |
| Later pipeline | **Block editor**: snap-together visual programming that generates scripts                                      | As for any script                  |

The builders' blocks, forms and help text are generated from the same schema as the language, so
they never drift from it.

## 4. Truth, appearance and knowledge

The engine keeps three layers for every game.

- **Truth:** roles, teams, life and death, and whose abilities work. Only the engine and the
  Narrator see all of it.
- **Appearance:** one shared step that every look at a player or thing passes through. That
  includes information abilities, death announcements, role reveals and scripts. Markers such as
  "registers as good" apply here, so a new "registers as" role works with every existing ability
  without changing them. Whether a subject registers the same way to every ability in a phase,
  or per look, is set per pattern. A decision made during one look is remembered, so repeated
  reads within a resolution agree.
- **Knowledge:** what each player has been told or believes, including a false belief about
  their own role. A player's screen is built only from their knowledge layer. That's invariant 1
  ("projections, not state") applied all the way through.

**Malfunction** is a flag on the acting ability. A malfunctioning ability still runs, but its
result is replaced according to its decision type (section 5). A player with a false belief about
their own role is shown, woken and prompted as that role, while their "ability" is treated as
malfunctioning.

**A worked example.** Rowan holds an information role and is malfunctioning tonight. Theo is on
the hidden team but may register as good.

1. The engine notes that Rowan's ability is malfunctioning, and why.
2. The targets come from the truth: Rowan's living neighbours, Theo and Kofi.
3. Each look passes through the appearance step. Theo's "may register as good" is a decision,
   made by the Narrator or by the configured policy.
4. The honest result is computed from those appearances.
5. Because of the malfunction, the result is replaced by the Narrator or by policy.
6. Rowan's knowledge gets one entry with what they were shown, and nothing about why.
7. The log records the whole chain: truth, appearance decisions, malfunction cause, the shown
   result, and who chose each part.

| Viewer                   | Sees                                                                           |
| ------------------------ | ------------------------------------------------------------------------------ |
| Rowan                    | Only the result they were shown                                                |
| Other players            | Nothing, unless the game makes the wake public                                 |
| Narrator                 | Truth and appearance side by side, and the full chain                          |
| Spectators and streamers | A player-like view, or the full truth on a broadcast delay, as the room allows |
| Everyone, at game end    | The full chain, in the reveal                                                  |

## 5. Information decisions

Choosing what a player learns is often the heart of running these games well, so it's
Narrator judgement first, and automation says plainly what it does.

Every information result has a **decision type**, which is part of the ability's definition and
its rules text:

| Type              | The decider may give                                               |
| ----------------- | ------------------------------------------------------------------ |
| **Must be true**  | Only the true answer (after appearances)                           |
| **May be false**  | The true answer or a false one                                     |
| **Must be false** | Any valid answer except the true one                               |
| **Arbitrary**     | Any valid answer, true or not                                      |
| **Random**        | Whatever the game's seeded random source picks. No person decides. |

**In Narrator-led games** the Narrator decides. Their prompt shows:

- the true answer;
- the answers the rule allows;
- hints: what the table and the player were last told about the same thing, so the Narrator can see
  what an answer would contradict ([ADR 0074](../adr/0074-hints-for-the-narrator.md)).

Hints never block a choice. Sometimes the right call is information that's plainly false even
from where the player sits, and that's for the Narrator to judge.

**In automated games** a named policy decides, chosen in the setup and labelled in plain words,
for example "true whenever allowed", "random among allowed answers" or "most misleading" (a
heuristic). Packs say which policies suit each ability ([ADR 0072](../adr/0072-information-policies.md)). Abilities that only make sense with a
human, such as judging whether something said aloud counts, declare `requires: facilitator`.
That flag is shown wherever packs are listed or configured, and unattended they fall back to a
stated default.

**Wording.** "May", "might" and "must" are defined glossary terms. Generated rules text uses
them exactly, in every language.

**Both answers are recorded:** the true answer, what was shown, and who or what chose it. The
end-of-game reveal shows every player the chain behind each piece of information they received.

## 6. Automation settings

Every step (timers, warnings, returning everyone to the circle, wakes, deaths) and every decision
can be automatic, automatic after a warning, handed to the Narrator, or manual. Timers, information, pace and the night's order are built, and the rest are to come (`REV11`). Settings come
in three layers, each adjusting the one above within limits:

1. **Pack:** the defaults and the allowed range. An ability whose information "may be false" can
   be left to the Narrator, or run as "random" or "most misleading" when automated, but never
   "always true".
2. **Setup:** overrides within that range, for example an 8-minute day with auto-return and a
   1-minute warning.
3. **Live game:** the Narrator changes a setting for this game only, for example handling
   tonight's deaths by hand or pausing a timer.

The Narrator's screen shows the setting in force and which layer it came from. Live changes are
logged and shown in the reveal. The presets "Fully automated", "Narrator assisted" and "Fully
manual" keep the common cases to one click.

## 7. Special cases

Three generic concepts cover the special cases of Narrator-led games, under our own names and
wording.

- **Interaction rules** patch how two or more specific roles work when they're in the same game,
  using the language's `override` construct.
  - Each rule has its own rules text, shown on the setup screen and to every player in that game.
    A setup lists the rules it shows ([ADR 0031](../adr/0031-setups-add-to-the-plan.md)).
  - Rules can target roles in other packs, so homebrew can add rules for how its roles meet
    official ones.
  - A setup names pairs known to interact badly that have no rule. The Narrator's board warns about
    them, and a random deal avoids them when it can.
  - Every rule gets a conformance test.
- **Drop-in roles** are for players who join after the start or leave before the end.
  - A setup has a separate pool of them, and the Narrator or a rule chooses the newcomer's team
    ([ADR 0034](../adr/0034-drop-in-roles.md)).
  - The seat lifecycle supports joining and leaving mid-game
    ([ADR 0033](../adr/0033-seats-join-leave-and-move.md)). The same machinery serves
    substitutes and replacements, which the research ranks as the second-biggest pain point.
  - The standard library provides a removal vote distinct from execution.
- **Game modifiers** change rules for the whole game rather than one player. They're often held
  by the Narrator, and cover house rules, accessibility adjustments and variants. They change the
  settings of the modules a game runs, and are listed where a game is started with what each does
  ([ADR 0080](../adr/0080-game-modifiers.md)).

## 7a. Player states and what they allow

Being dead (or jailed, removed, or anything else a game invents) is a **player state**, and every
state is a bundle of **capabilities** set by the pack, adjusted by the setup and changeable live
by the Narrator, with the same layering as automation settings (section 6). Nothing about death
is hard-coded.

- **States are defined by the pack.** The standard library ships `alive`, `dead` and `removed`.
  Packs can add their own (for example jailed, removed or ghost), and a player can be in more than
  one, such as dead and silenced.
- **Capabilities a state can grant or withhold:**
  - **voice and text:** speak in the square, whisper (and with whom: the living, the dead, the
    Narrator), open or join rooms;
  - **channels:** membership of channels such as a dead-only chat, a dead and Narrator chat, or a
    dead-only voice room (channels come from the pack,
    [table.md section 3](table.md#3-text-channels));
  - **votes:** whether they can vote, how many votes they hold and whether votes are used up (for
    example one vote after death, spent when used and restorable by an ability), and how much each
    vote counts;
  - **nominations:** whether they can nominate or be nominated;
  - **abilities:** whether their abilities still work, and whether they are still woken;
  - **visibility:** what others see about them (shown as dead, role revealed or not) and what they
    can see (for example a spectator-style view of other dead players' chat).
- **Votes are counters**, so "one vote after death", "two votes but each counts half" or "votes
  restored at dawn" are settings, not special code.
- **The table shows capabilities plainly:** a dead player's seat says what they can still do
  ("Dead · 1 vote left"), in text as well as appearance.
- **Every capability is a visibility and permission rule,** so it gets the same tests: for
  example, a dead player in a "dead and Narrator" chat can't be heard by the living.

**Built so far** ([ADR 0081](../adr/0081-player-states.md)): packs declare states that take away writing, voting, nominating or being nominated, and the Narrator or an ability sets them. What the dead can do is in the
vote's settings, the channels and each ability. States that stop abilities came later, and no state stops someone being woken ([ADR 0083](../adr/0083-states-that-stop-abilities.md)).

## 7b. Setups and dealing

How a setup becomes a seated, dealt game. As everywhere, the pack sets defaults and limits, the
setup adjusts them, and the Narrator has the final say before the deal is revealed. In games
without one, the host can change setup settings before the deal but never sees it.

**Composition: what's in play.**

- **Count tables:** the pack says how many of each team or category to use at each player count
  (for example 7 players: 5 on one team, 2 on the other).
- **Pool and in play:** a setup's role list can be larger than what's dealt. The actual roles
  are drawn from the pool, or chosen by the Narrator, within the counts.
- **Order on screens:** the compiled pack keeps teams, categories and a setup's roles in the order
  the author writes them. Screens such as the role sheet show groups in the pack's order and, by
  default, roles in the setup's. A setup's `role-order: by-timing` lists roles by when they act
  instead: first-night wakes in the night order, then later-night wakes, then the rest. The night
  order is shown on its own either way. Reordering is a patch release.
- **Constraints:** roles that must always be in play, roles that can't appear together, roles
  that need another role present, and limits on duplicates.
- **Roles that change the setup:** a role in play (not merely on the role list) can adjust the
  counts, for example one more of one category and one fewer of another.
  - **The role defines every option it allows.** It may have one fixed change, or several to choose
    from, such as "one more or one fewer of the awkward good roles". Nothing outside its options is
    allowed, so the pack enforces the rule.
  - **Who picks** among several options is the pack's choice: the Narrator, or the seeded random
    source in games without one. The pick is an information decision (section 5), logged and shown
    in the reveal.
  - **The board previews** the counts each option gives before the deal.
  - **Players never see the adjusted counts.** They see only the pack's standard table for their
    player count.
- **Decoy roles:** not-in-play roles a pack can give to a team to bluff with, chosen at random or
  by the Narrator, under the information-decision rules (section 5). A setup's `bluffs` setting
  says who's shown them, how many, and from which categories. A role someone believes they hold
  is never a bluff.
- **False self-belief:** a setup's `believes` setting names roles whose holders are told they hold
  a role of some category that isn't in play. The Narrator picks it during review, or the seed
  does. The seat wakes with that role at night and holds its abilities, which always malfunction:
  what it learns is false and what it does has no effect. Only the Narrator sees the belief.
- **Marks at the deal:** a setup's `marks` setting places a marker the ability language reads,
  such as a decoy that a check always reads as guilty, on a seat of the Narrator's or the seed's
  choosing, when a given role is in play. Only the Narrator sees it.

**Seating: who sits where.**

- Seats are set **by the Narrator**, online in the order people joined to begin with, or, in person, **as people actually sit**, recorded by the Narrator. Online, they can also be set **randomly** or **by players** choosing in the lobby ([ADR 0183](../adr/0183-at-the-online-table.md)). The Narrator can
  rearrange before the deal.
- **Seats are fixed before roles are dealt,** so seating can never hint at roles.
- **Seat rules for roles,** set by the pack or setup: "never next to" or "within two seats of" a
  role or team, or "not at an end" in a row. An automated deal re-draws until every rule holds; a
  Narrator dealing by hand sees a warning on the board instead.

**Dealing: how roles reach players.**

- **Methods:** random from the game's seed (reproducible and checkable), by hand by the Narrator,
  mixed (some roles fixed by the Narrator, the rest random), or, in person, players draw physical
  tokens and the Narrator records them on the board.
- **Review before reveal:** in Narrator-led games the Narrator sees the whole deal on the board
  and can swap or re-deal before anyone sees a role. Once every seat has a role, the board also
  offers the setup's beliefs, bluffs and marks: what each believing seat thinks it holds, which
  roles not in play are shown as bluffs, and where each mark goes. Each offers only what fits
  the deal, and anything left alone is drawn from the seed at the reveal.
- **The reveal:** each player sees their role privately, confirms "I've seen it", and can look
  again at any time. Staged dealing (section 1) handles roles revealed later; teammates who know
  each other learn so at the first point the pack defines.
- **What players learn at the reveal:** a setup's `knows` setting says which seats learn what
  about which others, by role, team or category, such as thralls learning which seat holds the
  wisp. Each rule can be skipped below a player count.
- **Role changes mid-game** are engine events with the usual visibility, like any swap effect.

**Preferences and fairness** (all optional).

- **Player preferences:** "new, please no complex roles", opting out of a team, and access needs
  (a text-only player never gets a role that needs voice). Automated deals treat them as soft
  weights, and Narrators see them as hints. They are never hard rules, because a hard rule would
  leak information.
  **Built so far** ([ADR 0082](../adr/0082-preferences-in-the-deal.md)): simple roles and teams, in person and online.
- **Spreading teams around:** a group can lower the chance that a player gets the same team again
  across recurring sessions. Built online and in person ([ADR 0084](../adr/0084-spreading-teams-around.md)).
- **Nothing about the deal is shown to players** during the game: not preferences, re-draws or
  seeds. The reveal and the recap show what was dealt in the end. The reveal says how many times the roles were drawn again.

**Tests.** For generated setups, every deal meets the count tables, constraints and seat rules; a
player's view reveals nothing about the deal, re-draws or other players' preferences; and the
same seed and settings always give the same deal. Beliefs, bluffs, marks and what players learn
at the reveal each have a test of who sees them.

**In a pack**, a setup's `settings` hold all of this: `counts`, `max-copies`, `constraints`,
`shape`, `seat-rules`, `teams-that-know-each-other`, `knows`, `bluffs`, `believes` and `marks`.
The setup module's [configuration](../../crates/hushfire-stdlib/src/setup/config.rs) defines
their form.

## 8. Pack files

**Format.** Authors write YAML. It allows comments, and defaults are filled in for them. It's
restricted to a safe subset with no implicit type guessing, so `NO` stays a string. JSON is valid
YAML, so authors can use JSON instead. Installing a pack compiles it:

1. It validates the pack against a schema generated from the Rust types.
2. It fills in every default.
3. It resolves references between files.
4. It pins dependencies.
5. It writes one canonical JSON form, with fixed key order and no comments, and a fingerprint.

The engine, server, database and wire protocol only ever see the canonical form, and the in-app
builders save it directly.

**Layout.** A pack is a folder, zipped to share:

```text
my-pack/
  pack.yaml            # manifest: id, name, version, licence, provenance, rating, modules, dependencies
  roles/               # one file per role
  setups/
  rules/               # shared abilities, abilities the game has, presets, overrides, declarations
  scripts/             # Rhai, if any
  i18n/<language>.ftl  # Fluent translation files; the base language is complete
  art/                 # icons and images, each with a text description
```

**Abilities.** Each role's file lists its abilities, written out or as a preset with arguments. The
compiled pack holds them in full ([ADR 0020](../adr/0020-abilities-in-packs.md)). Compiling also
checks that the modules the pack uses can run every one.

**Contents.**

- **Licence and provenance are required.**
  - The licence is an SPDX identifier. Provenance says whether the content is original or
    adapted, from what, and under which licence, per [CONTENT_POLICY.md](../../CONTENT_POLICY.md).
    The compiler refuses a pack without them.
  - Art can carry its own licence and credit.
  - What licences an instance accepts is an operator setting. The default matches the repository
    (licences that allow commercial use), and the flagship keeps the default. Operators can widen
    it on their own instance at their own responsibility. Packs under non-commercial licences
    can't be used in paid listings.
- **Content rating.**
  - Every pack declares its rating and content tags from a short fixed list, checked at review.
  - Ratings tie into each space's audience setting, so a space only offers packs rated for its
    audience (Adults only, Mixed 13+ or Teens only). The setup screen shows the rating.
  - Pack text (names, rules text, flavour) goes through the same text checks as player names.
- **Languages.**
  - One Fluent file per language, with a complete base language.
  - The tooling reports how complete each language is.
  - Missing card text falls back to the generated exact text, and anything else missing falls
    back to the base language.
- **Icons and art.**
  - SVG preferred, so art is small, sharp and can follow theme colours. Images are allowed within
    size limits.
  - Every image needs a text description, and role icons must work without colour
    ([ADR 0005](../adr/0005-accessibility.md)).
  - A role without one gets a mark made of its initials, in a shape its team shares.
- **Dependencies.**
  - A pack can build on another, naming it and a version range.
  - It can add roles, setups, modifiers and interaction rules, but can't silently change another
    pack's roles. Any change is an explicit interaction rule, visible to players.
- **Limits.** Size limits per pack and per file keep packs quick to load on phones and cheap to
  host.

## 9. Rules text

- **Exact text** is generated from the ability's parts through translated templates, kept with the
  app's own words ([ADR 0101](../adr/0101-exact-rules-text.md)).
  - It always matches what the ability does and uses "may", "must" and "might" exactly.
  - It's the source of truth: shown in the Narrator's reference, one tap away on every card,
    and read in full by screen readers.
  - Translating the templates once per language makes every pack playable in that language.
- **Card text** is optional: a shorter or more flavourful version that players see first.
  - The validator warns where it can check, such as a "might" on a "must be false" ability or a
    missing number.
  - Where a card-text translation is missing, the exact text is shown.
- The meanings of the exact text's special words, such as "must" and "might", are listed under it.

## 10. Versioning

- **Games are pinned** to the exact compiled pack they started with, by fingerprint. They also
  record the engine and standard library versions. Replays apply recorded outcomes, so they
  always run as played ([ADR 0006](../adr/0006-game-log.md)).
- **Packs use semantic versions**, checked by the compiler, which compares old and new and refuses
  a release that understates its changes:
  - **Patch:** wording, translations, art. Nothing plays differently.
  - **Minor:** new roles, rules or modifiers. Existing roles play the same.
  - **Major:** existing roles play differently, or roles are removed.
- **Setups** follow patch and minor releases automatically. For a major release the Narrator
  sees a short summary of what changed, and chooses to upgrade or keep the old version. An open
  room does the same.
- **Compatibility:** interaction rules and dependencies state the versions they work with, and the
  setup builder flags mismatches.
- **Retention:** old versions are kept while any game, replay or setup uses them, unless the
  operator takes the pack down.

## Next steps

1. **Spike** (done): implement the language parts in `hushfire-engine` with about 20 presets that
   between them use every part. Add property tests that every ability finishes within budget and
   replays identically.
2. **Five additions** suggested by the mapping, adopted as part of version 1 (section 2) and built
   in the spike (done):
   - remembered decisions on `pick`;
   - an entry policy for roles that enter play mid-game;
   - a context binding for borrowed abilities;
   - a declared signature on every ability (targets, behaviour when borrowed or doubled);
   - a falsifier for each type of fact.
3. **Two engine services:**
   - Re-running an ability as if healthy, to detect abnormal results.
   - A check for trigger cycles between abilities, plus a deterministic runtime budget. Each
     ability finishes on its own, but chains of triggers need this to keep the promise in
     section 3.
4. **The Rhai and Starlark trial** (done: Rhai, [ADR 0018](../adr/0018-pack-scripting-language.md)).
5. **ADRs** for the decisions of ADR weight in this section:
   - core plus standard library (done: [ADR 0008](../adr/0008-core-modules-and-packs.md));
   - the ability language (done: [ADR 0007](../adr/0007-ability-language.md));
   - YAML compiled to canonical JSON (done: [ADR 0009](../adr/0009-pack-format.md));
   - the three layers (done: [ADR 0010](../adr/0010-three-layers.md));
   - versioning (done: [ADR 0011](../adr/0011-pack-versioning.md));
   - scripting (done: [ADR 0018](../adr/0018-pack-scripting-language.md)).
