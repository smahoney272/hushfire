# Engine

This section describes how a game runs:

- who is in charge of the game state, online and at a real table;
- how players' choices become events and resolve;
- when each person learns what;
- how time enters;
- how mistakes are corrected;
- what happens when people drop out;
- what is stored, and for how long;
- what spectators see.

It's written for contributors. Read it with [game-model.md](game-model.md), which describes what
the engine runs. Requirements for the table itself (private wakes, notes, streaming) are in
[table.md](table.md).

## At a glance

- The engine is a pure function of (compiled packs, event log, seed). It runs on the server and,
  through WebAssembly, in the browser.
- **Online, the server runs the game.** **In person, the Narrator's device runs it**, keeps
  going without internet, and uses the server to reach players' phones and to back up.
- **Games without a Narrator** are run by the rules, with an optional **host** who manages the
  game but sees only what a player sees.
- Players send **commands**. The authority checks them with the engine and turns them into
  **events**, and each person is sent only their **projection**.
- Nights can resolve **in order** or **all at once**, as the pack chooses. Independent steps can
  wake in parallel to speed up online play.
- **When** someone learns something is treated as information too. Results are released at
  scheduled points that depend only on public facts.
- Time enters as **deadlines**, fired by the authority. The engine never reads a clock.
- **Nothing is deleted** from the log. Mistakes are fixed with drafts, direct edits and rewinds
  that keep the old steps.
- The log refers to **seats, not people**, and data is kept in tiers with defaults for minors.
- Spectators get one of **four view levels**, including a delayed truth view for streams.

## 1. How a game flows

These rules come from [ADR 0001](../adr/0001-tech-stack.md) and the invariants in `AGENTS.md`.

1. A player or the Narrator sends a **command**: "nominate Theo", "target Kofi tonight", "end
   the night". A command is a request, not a fact.
2. The **authority** (section 2) runs the command through the engine. The engine either rejects it,
   with a reason the client can show, or produces one or more **events**: "Theo was nominated",
   "Kofi was targeted".
3. Events are appended to the **event log**, which is the game's record. State is rebuilt by
   replaying the log, and snapshots only make that faster (section 8). What the log holds is
   described below.
4. Every event type declares its **visibility**. From the log, the engine builds each person's
   **projection** from their knowledge layer ([game-model section 4](game-model.md#4-truth-appearance-and-knowledge)).
5. Projections are delivered at the right moment (section 4), and clients update. What a screen
   receives is in [screen-format.md](screen-format.md).

The engine is a pure function of (compiled packs, event log, seed): no I/O, clock, threads,
global state or panics. Time and randomness come in as inputs (section 5). Because the browser
runs the same engine, it can respond instantly, for example by showing which targets are legal. A
modified client can't cheat, because the authority checks every command again.

**What the log records** ([ADR 0006](../adr/0006-game-log.md)):

- **Inputs and outcomes, linked.** Each accepted input (a command, a Narrator or policy decision,
  a timer firing) is logged, followed by the outcome events it produced. Each batch names the
  engine version that produced it.
- **Loading and replaying apply the outcomes.** They never re-run the rules, so a later rules fix
  can't change what happened in an old game.
- **Rewinding re-runs the inputs** after the corrected step (section 6).
- **Free text stays out of the log.** Chat, notes and other free text are stored separately, and
  the log holds only a reference, so text can be deleted on schedule (section 8). A replay shows
  "message no longer available" where text has gone.
- **The seed stays with the authority until the game ends.** Players' browsers run the same
  engine, so a leaked seed could reveal the deal. A player's browser works only from their
  projection, and a rejected command's reason says nothing that player couldn't already know.

## 2. Who runs the game

- **Online, the server is the authority.** Clients predict, but the server's result is final.
- **In person, the Narrator's device is the authority** and runs the engine.
  - When there's internet, the server relays to players' phones: each player gets their
    projection (built on the Narrator's device) and their prompts, so they can pick targets,
    vote and read their role.
  - If the connection drops, the game carries on. Phones show "Ask the Narrator", the
    Narrator enters choices on their own screen, and phones catch up when the connection
    returns.
  - The log is backed up to the server whenever there's a connection.
  - The Narrator already sees and controls everything, so running the truth on their device
    adds no new way to cheat.
- **One authority at a time.** The authority is recorded in the log with an authority number
  that increases on every handover. A device that has been replaced becomes read-only when it
  reconnects, so two devices can never both run a game that players' phones are in. How a game
  moves, by a link or by a file, is in [ADR 0168](../adr/0168-moving-a-game.md).

**Games with or without a Narrator.** Each pack says whether its games need a Narrator, can
have one, or never have one. Some games (team missions, secret government, fully automated
elimination) are played entirely by the rules.

- **A game without a Narrator has a host:** the person who created it or was given the role.
  The host has a **player's visibility and nothing more**. If they are seated, they see exactly
  what their seat sees; if not, they see the public view.
- **What a host can do** is limited to things that need no hidden information: manage the lobby
  and seats, start the game, change settings before the start, pause and resume, extend a timer,
  replace or remove a player who has gone (section 7), and end the game early (recorded as
  abandoned). Every host action is a public event, shown to everyone at the table.
- **What a host can't do:** see hidden state, make information decisions, or correct the game.
  Those are the engine's (through the setup's policies) and, for corrections, space moderators'
  (section 6).
- **The host role can pass** to another player, automatically if the host leaves. A game can have
  no host at all (for example matchmaking games); then the vote-to-pause and removal rules cover
  what a host would do.
- **A game with a Narrator** can still have a separate host for the lobby, but the Narrator holds
  every host power too.

Delivered in stages: in milestone 1 the Narrator's device runs the game, backs it up, and
reaches phones through the server when online. Moving a game between devices came later ([ADR 0168](../adr/0168-moving-a-game.md)).

## 3. Night actions and resolution

- The night-order module supports two styles, and a pack can mix them:
  - **Ordered** steps: each resolves before the next role wakes, so "malfunction first" affects
    everyone after it.
  - **Simultaneous** steps: everyone submits, then priority tiers resolve the choices, using a
    visit graph (who targeted whom).
- Each choice is a private "action submitted" event, visible to that player and the
  Narrator. Resolution produces its own events, each with its own visibility.
- Ties are always broken the same way: by priority tier, then the pack's stated order, then seat
  order, then the seeded random source.
- A player who doesn't act in time gets the pack's default: no action or a random target.
- In Narrator-led games the night order is the Narrator's **checklist**. They can reorder
  or skip the steps still to come, for that night, and everyone is told
  ([ADR 0077](../adr/0077-changing-tonights-order.md)).
- **Safe parallel wakes** ("Speed up nights", a setup option the Narrator can turn off):
  - Steps share a slot when nothing the first does could change who wakes for the second, what
    they're asked or what they know. That's worked out from the pack's abilities and settings, never
    from the game ([ADR 0078](../adr/0078-choosing-at-the-same-time.md)).
  - Property tests check that the result always equals the one-at-a-time order.
  - Parallel wakes only speed up collecting choices. When results are delivered is section 4.
- **Day actions** are abilities players use by day, whenever they choose. One may wait for an
  answer from another seat or the Narrator, and several can wait side by side:
  - A player whose action is waiting can't use another until it resolves. Anyone else can, so a
    refusal never shows a player that someone else's action is waiting.
  - Each waiting action resolves when its own answer arrives, in the order the answers arrive.
    Answers come one at a time as commands, so the result is the same on every replay.
  - A seat that two actions ask is asked one thing at a time, in the order the actions asked.

## 4. When information arrives

The time a player receives something is part of what they see, so it follows the same rule as
everything else: it must not reveal hidden state.

- **Results are delivered at release points, not when they're ready.**
  - Each night has a delivery schedule built only from public facts: the role list, the setup and
    the number of seats.
  - A result is held until its release point, whether it was computed instantly, picked by a
    policy, or typed in by the Narrator.
  - So a player can't reason "my information came too fast for the Narrator to have changed
    it", or "someone was woken early, so that role is in play".
- **Every player's night has the same shape.** Everyone gets the night screen at the same
  moments. Players with nothing to do, and roles on the role list that aren't in play, get padded
  wake slots of the same length.
  - **Ordered nights:** every role on the role list gets its slot in the published order, in play
    or not.
  - **Simultaneous and parallel nights:** everyone is prompted at once and results are released
    together.
- **A planning step can open each night** in Narrator-led games, if the pack or the Narrator asks for one ([ADR 0185](../adr/0185-preparing-the-night.md)). A prepared answer is used only if its question is still the same when its turn comes.
  - The Narrator sees the state and a summary of what tonight needs: who wakes, who is
    malfunctioning, which decisions are theirs.
  - They can prepare information before anything is released. Players see only "night has
    fallen".
  - The night's least length counts from here, and the Narrator can take longer.
- **Human pace is the remaining limit.**
  - Release points remove every timing leak the engine causes. But results can't be released
    before the Narrator decides them, so a night full of hard decisions can run longer, as at
    a physical table.
  - To keep nights steady, the Narrator can prepare tonight's answers during the day, and
    setups can set a minimum night length long enough that most nights end at the same time.
    A night that's ready sooner looks unfinished to everyone but the Narrator, who can end it
    early.
- **Tested like any visibility rule:** given the same public facts, every player's delivery
  schedule is identical, whatever the hidden state.

## 5. Time

- **Deadlines are data.** The engine records a deadline in the game state, for example "day ends
  at 20:41:30". It never counts down itself.
- **The authority fires them.** The authority (the server online, the Narrator's device in person) holds
  the real timer and appends a "time's up" event when it fires. It also stamps every command as
  it arrives.
- **Any module can set one** and hears when it fires, unless the phase has an exit waiting on it.
  Deadlines are public, and entering a phase ends them all
  ([ADR 0030](../adr/0030-module-timers.md)).
- **Every wait for players can have one.** With the setting `seconds`, the module for reading roles,
  night slots, votes or a last shot goes on without whoever hasn't acted: their role counts as read, their
  choice takes its default, their ballot isn't counted, and their shot is passed up. The length is the same whatever is
  hidden. Without the setting, the game waits, for the Narrator to move it on.
- **Pause, extend and reset are events** that move the deadline, including "restart whenever a
  vote changes". Replays use the recorded events, not the clock.
- **Phones show countdowns** from the deadline, corrected for clock differences. No per-second
  updates are sent.
- **Grace window:** a command that arrives within 2 seconds of the deadline still counts.
- **Accessibility** ([ADR 0005](../adr/0005-accessibility.md)):
  - Warnings come before every deadline, on screen, through screen readers, and by sound and vibration ([ADR 0182](../adr/0182-warnings-before-time-runs-out.md)).
  - The Narrator or host can give a player extra time to answer. Every timer that waits for answers gets longer, so nobody can
    tell who it's for ([ADR 0076](../adr/0076-extra-time-for-a-player.md)). Discussions can only be extended for everyone.
- **Long deadlines** (hours or days) work the same way. They show when they end in each player's time zone, and a player can save a reminder in their calendar.

## 6. Correcting mistakes

The log only ever grows. This keeps the record honest, and keeps syncing and backups simple.

| Tool                         | When                              | Milestone              |
| ---------------------------- | --------------------------------- | ---------------------- |
| **Confirm before it counts** | Before players have seen anything | 1                      |
| **Direct edits**             | Any time                          | 1                      |
| **Rewind to a point**        | A mistake found later             | 1 (engine), 2 (screen) |

- **Confirm before it counts.** Narrator choices that players haven't seen, such as a night's
  choices, stay a draft until confirmed ("End night"), so fat-finger mistakes are just edits. In
  automated games, players can change their choices until the phase locks.
- **Direct edits.** The Narrator edits state (life, markers, roles, votes). Each edit is a logged event, and can have a reason that only Narrators read. The reveal shows what was corrected ([ADR 0178](../adr/0178-going-back-to-an-earlier-step.md)). An edit changes one thing, so correcting a
  death and telling the table are two: the first is `Edit::Truth`, the second `Edit::Announce`.
- **Rewind to a point.** The boards do this in two presses: the Narrator goes back, does the step again, then puts back what came after ([ADR 0178](../adr/0178-going-back-to-an-earlier-step.md)).
  - The Narrator picks the step where the mistake happened and enters the right input, and the
    engine replays everything after it. To the Narrator this is one "undo to here" button.
  - The old steps stay in the log, marked as replaced, so replays and the reveal show "night 2
    was corrected".
  - The log records who went back. The engine refuses a player or a host.
  - The engine compares the old and new versions and lists **what players were told that is now
    different**. The board lists it. The Narrator decides how to handle it at the table: announce a correction,
    send new information, or leave it. Nothing a player already saw is changed quietly.
  - Rewinding past something hard to undo, such as an execution or the end of the game, needs a
    second confirmation.
  - In the engine, this is `Authority::correct`: a rewind, the right inputs, then every later
    input that still fits, played again. It returns the inputs it had to leave out and, for each
    player and the public, the events they'd seen that no longer stand and the ones they see now.
    `Authority::hard_to_undo` lists the deaths and the end of the game a correction would undo,
    and an unconfirmed correction that undoes any is refused with `needs-confirmation`.
- **Who corrects:** the Narrator in Narrator-led games. In automated games it's whoever moderates the space, with the change in the audit log and the players told. They see nothing hidden, so they can go back to when a phase began or mark a player dead or alive ([ADR 0179](../adr/0179-when-a-game-without-a-narrator-goes-wrong.md)).

## 7. Disconnects, pauses and handover

- **A player drops out.**
  - Their seat is held. On reconnect they catch up from the log, filtered to their projection.
  - Others see "reconnecting…" only after a short delay, and never during a private wake, so a
    wake never looks like a disconnect.
  - Missed choices take the pack's default (section 3).
- **A player is gone for good,** after a time set in the setup. In order:
  1. The seat is offered to a replacement from the waitlist or the spectators, who takes over
     that player's knowledge.
  2. Otherwise the seat continues on automatic defaults and stays alive.
  3. As a last resort, the Narrator or a moderator removes the player under the pack's rule.

  A Narrator chooses who takes it. In automated games it's offered to everyone waiting after two minutes, or as long as the setup says, and the host can choose sooner ([ADR 0179](../adr/0179-when-a-game-without-a-narrator-goes-wrong.md)).

- **Pauses** ([ADR 0066](../adr/0066-pausing.md)): the Narrator can pause at any time, which stops timers and answers. In automated games
  players can vote to pause, with a limited number of pauses each.
- **The Narrator drops out:** online, the game pauses automatically after 30 seconds, and
  they carry on when they're ready. In person, the game resumes on another device from the last backup.
- **Co-Narrators** ([ADR 0068](../adr/0068-co-narrators-and-handover.md)). An online game can have several Narrators with the full view.
  - Any of them can make a decision. The first confirmation wins, and the others see who decided.
  - The **lead** alone can rewind, end the game or change settings.
- **Handover.** A Narrator who has to leave can pass the game to a co-Narrator, a space
  moderator, or a player. A player who takes over leaves the game as a player, and their seat is
  replaced. A co-Narrator can take over once the lead has been gone for 30 seconds. Every handover is logged and shown in the reveal.
- **Server failures:** app servers hold no game state that isn't in the log, so a room reloads on
  another server and clients reconnect automatically.

## 8. Storage and retention

- **The event log** is append-only, as text in Postgres. Compressing it, splitting it by month and moving finished games to object storage wait until an instance is big enough to need them (`REV14`).
- **Snapshots** at each phase change would make reloads faster. They'd be a cache, always rebuildable from the log. Reading a game back from its log has been fast enough without them (`REV14`).
- **Seats, not people.** The log refers to seats. A separate table links seats to accounts, so
  erasing a person deletes the link and replays show "former player".

Retention. Operators choose how long unused rooms, the audit log, what people write and minors' games are kept. A space can shorten the last two, and keep any game for less ([ADR 0177](../adr/0177-choosing-how-long-things-are-kept.md)). These are the usual times:

| Data                                                  | Kept                                                                                                           |
| ----------------------------------------------------- | -------------------------------------------------------------------------------------------------------------- |
| Game events                                           | While the space has history on. In spaces for minors, 90 days, then a summary.                                 |
| Game summary (setup, winners, roles, anonymous stats) | Kept. Contains no free text.                                                                                   |
| Chat and other free text, including notes             | 30 days, unless attached to a report or a legal hold                                                           |
| Voice                                                 | Never recorded. The later opt-in report buffer is off where minors can join; only the operator can turn it on. |
| Moderation evidence                                   | As the law requires, stored separately and audit-logged                                                        |
| In-person backups on the Narrator's device            | Deleted from the device once the server has a copy, unless the Narrator keeps one                              |

People can delete their account. That removes their seat links and deletes their free text,
except anything under a report or a legal hold. They can also hide a game from their public
history and export their data. These defaults follow COPPA, the UK Children's Code and GDPR.

## 9. Spectators

Every spectator view is a projection, so the visibility tests cover it.

| View                | Sees                                                                        | Typical use                                    |
| ------------------- | --------------------------------------------------------------------------- | ---------------------------------------------- |
| **Public**          | Public facts only: who's alive, votes, announcements, the square            | Anyone browsing a public game                  |
| **Follow a player** | Exactly what one player sees, with that player's agreement                  | Learning, watching a friend, a player's stream |
| **Truth, delayed**  | The Narrator's view, a fixed delay behind the live game (default 5 minutes) | Streams and broadcasts                         |
| **Truth, live**     | Everything, live. Granted only by the Narrator, to named people.            | Co-Narrators, trainee Narrators                |

- The delayed view is built from an older point in the log, not from the live state with a timer
  added, so a bug can't send the live state early.
- Spectator chat is a separate channel that players can't see. Dead players stay players.
- A player who leaves the game becomes a spectator at the public or delayed level, never live
  truth.
- Each game chooses which levels are open and the delay length. In spaces for minors, spectating
  is limited to members of the space. Spectator counts can be shown or hidden.

What each level receives on screen, and how spectators fit room audiences and ages, is in
[screen-format.md](screen-format.md#viewers-without-a-seat).

Streaming features built on these views (overlays, delay-locked widgets, recap cards, replays)
are listed in [table.md](table.md).

## Testing

The engine's promises are tested as properties, with `proptest`, over generated games:

- **Determinism:** the same packs, log and seed always produce the same state.
- **Replay equals live play:** rebuilding from the log matches the state built step by step.
- **Inputs agree with outcomes:** re-running a log's inputs on the engine version that produced
  them gives exactly the recorded outcomes.
- **The seed never leaves the authority** during a game: no projection or message contains it.
- **Visibility:** each event and projection has tests showing who can and can't see it, with
  `insta` snapshots of projections.
- **Timing:** given the same public facts, delivery schedules don't depend on hidden state.
- **Parallel equals ordered:** safe parallel wakes produce the same result as one at a time.
- **Rewind:** a rewind followed by a replay matches a game played correctly from the start, and
  the "what players were told that changed" list is complete.
- **Delayed views** never include events newer than the delay.
- **Termination:** every ability, and every chain of triggers, finishes within budget
  ([game-model next steps](game-model.md#next-steps)).

## Next steps

1. Write the event and command types in `hushfire-engine`, each with its visibility declared,
   alongside the ability-language spike from game-model (done).
2. Build the release-point scheduler and the timing visibility test early. It's easy to get
   wrong once more features depend on it (done).
3. Prototype the in-person path: the engine as authority in the browser, the log in IndexedDB,
   append-only backup and the authority number (done). The engine runs in the browser as the only
   authority, saves the game in IndexedDB, backs up encrypted to the server and relays to players'
   phones.
4. ADRs for the decisions of ADR weight in this section:
   - authority online and in person (done: [ADR 0012](../adr/0012-game-authority.md));
   - append-only corrections (done: [ADR 0006](../adr/0006-game-log.md));
   - release points for information timing (done:
     [ADR 0013](../adr/0013-release-points.md));
   - seat-based storage and retention (done:
     [ADR 0014](../adr/0014-seats-and-retention.md)).
