# Screen format

Version 2 adds free text: the `write` prompt kind and the words beside the view
([ADR 0025](../adr/0025-free-text-in-prompts.md)). The Rust types in
`crates/hushfire-engine/src/screen` are the reference.

This section describes what a screen receives from the engine, how it answers, how updates arrive,
and how the format changes over time. It covers a player's screen, the public screen and the
Narrator's, in person and online.

It's written for contributors. The decisions and the reasons for them are in
[ADR 0019](../adr/0019-screen-format.md). The sketches below show shapes, not field names.

## At a glance

- The engine sends a **ready-to-draw view**, and screens only draw it.
- Everyone gets the same public **table**. A player also gets a private **you** section, and the
  Narrator gets a **narrator** section with the truth.
- A screen learns what it can do from **prompts**: five general kinds, each labelled with its
  mechanic.
- Each update carries the **whole view, plus only the new story log lines**.
- The format has **one version number**, and the older side updates itself.
- TypeScript types are **generated from the Rust types** with `ts-rs`.

## 1. The view

| Viewer                                     | Receives                                             |
| ------------------------------------------ | ---------------------------------------------------- |
| A player                                   | `table` and `you`                                    |
| A host without a seat                      | `table`, and the host's prompts (choice 1 below)     |
| A spectator on the public view             | `table`                                              |
| A spectator following a player             | `table` and that player's `you`, without answering   |
| A spectator on the truth, delayed          | `table` and `narrator`, as they stood the delay back |
| The Narrator, and named live-truth viewers | `table` and `narrator`                               |

Viewers without a seat, and what they never receive, are described under
[Viewers without a seat](#viewers-without-a-seat).

**`table`** holds public facts only, so it's the same for every viewer:

- the phase, the day number and the night's public slot;
- where each public track stands, such as missions passed, with the steps that mean something;
- each seat in order, with whether it's alive, badges such as "1 vote left", and publicly revealed
  facts such as a role;
- the published role list;
- deadlines: which are set, for how long, and whether they're paused;
- whether the whole game is paused, and why;
- the vote in progress: what it's on, who may vote, the ballots or who has voted, the totals and
  what's needed ([voting.md section 5](voting.md#5-what-each-person-sees));
- the result, once the game ends.

**`you`** holds what this player alone may know:

- their seat;
- what they've been told, such as their role, their teammates and night results, in order;
- their prompts (section 2).

**`host`** holds the prompts of a game's host, in a game with no Narrator. It's built from the public projection, so
it's the same for every viewer, but only the host's answers are taken.

**`narrator`** holds the truth:

- for each seat: its true facts, how it appears to abilities, everything it has been told with
  whether each item was true and who chose it, and **the same `you` section that player receives**;
- the night checklist: the slots, who is awake and who hasn't chosen yet;
- results waiting for a release point;
- the Narrator's own prompts.

Show cards, answering for a player with no phone, and relaying to phones all use a seat's `you`
section, so the Narrator sees exactly what that player would.

**A player's view is built only from that player's projection and the game's public settings.** The
code that builds it is never given the game state, so it can't leak what it can't read. The types
for players have no field for hidden information.

**Text is sent as keys, not sentences.** The view names a message and its details, such as
`vote-opened` with a seat. The screen looks up the wording in the pack's text, then the standard
library's, in the player's language.

**Free text is sent by reference.** It's kept outside the log, so the view names a stored text by
its identifier, and the words come beside the view, in the same update (section 3).

**People aren't in the view.** The engine knows only seats
([ADR 0014](../adr/0014-seats-and-retention.md)). Names, pronouns and who is connected come from the
room, beside the view (section 3).

### Mechanics describe themselves

Each module turns what a viewer may see into prompts, badges, story lines and, for voting, the vote
in progress. This is a new part of the module interface
([ADR 0008](../adr/0008-core-modules-and-packs.md)). A mechanic with nothing special to draw still
works on every screen through its prompts, badges and story lines.

### Viewers without a seat

Status: **decided**, with the choices made set out at the end of this subsection. All of it is built.

Everyone gets a view built from one of the engine's three viewers
(`crates/hushfire-engine/src/visibility.rs`): a **seat**, the **public**, or the **truth**. Someone
without a seat is never a seat viewer, except a spectator following a player, who sees through that
player's seat. Who may watch at which level is in [engine section 9](engine.md#9-spectators). This
says what each of them receives.

**Today.** The engine gives any viewer without a seat the public view: `table`, and the public
story log. An online room has a host where the rules run its games, and can be watched at the public level
from a link of its own ([ADR 0096](../adr/0096-watching-a-room.md)). In a space or group the other levels can be opened too ([ADR 0166](../adr/0166-seeing-more-than-the-table.md)). The in-person board's shared table display is the public
view. The day clock and the vote already accept a host's commands (pause, extend, close a vote, end
the day's voting), and the view's `host` section offers the vote's.

**An unseated host** runs a game without a Narrator
([engine section 2](engine.md#2-who-runs-the-game)).

- They receive the **public view**: `table` and the public story log, the same as a public
  spectator.
- **What a host can do** is in the view's `host` section (choice 1). It's built from the public projection, so every viewer is
  sent the same one, and changing hosts sends nobody a new view. Only the host's answers are taken.
- **A seated host** receives their seat's view, and uses the same prompts.
- **In a game with a Narrator,** a separate host runs only the lobby. Once the game starts, the
  Narrator holds the host's powers, and the host is a player or a spectator like anyone else.

**Spectators,** at each level from engine section 9:

| Level               | Built from                             | Receives                                                                           |
| ------------------- | -------------------------------------- | ---------------------------------------------------------------------------------- |
| **Public**          | The public projection                  | `table`, the public story log, and the `room` message                              |
| **Follow a player** | That player's projection               | `table` and that player's `you`, with its prompts shown but not answerable         |
| **Truth, delayed**  | The truth, from a point the delay back | `table` and `narrator` as they stood then, without the Narrator's own prompts      |
| **Truth, live**     | The truth                              | `table` and `narrator`. Whether co-Narrators can act is designed with co-Narrators |

- **The same messages and rules as everyone else** (section 3): a view only when that viewer's view
  changes, steps counted over what that viewer could see, and a whole view on reconnecting.
- **Answers from a spectator are refused** by the authority, whatever their level. The engine
  already leaves this to the caller: it treats any truth viewer as the Narrator.
- **A delayed viewer's `room` message is delayed too,** so the deadline they see matches the view.
- **Following needs the player's agreement,** given in the game and withdrawable. When it's
  withdrawn, the follower drops to the public view at once. Whether following is live or delayed is
  choice 2.

**What a viewer without a seat never receives:**

- any seat's `you`, except the one they follow, with that player's agreement;
- `narrator`, except at a truth level;
- the live truth, unless the Narrator named them; a player who leaves the game never gets it;
- a prompt they can answer, except a host's own;
- anything sent because something hidden happened: a view, a step, a "reconnecting" notice;
- anyone's age or band ([ADR 0022](../adr/0022-guest-ages-and-room-audiences.md)).

Spectator chat is a channel players can't read ([engine section 9](engine.md#9-spectators)), and
dead players stay players, with their seat's view.

**Audiences and ages.** Watching is a way into a room, so it gets the same check as joining
([safety.md section 2](safety.md#2-ages-and-audiences)):

- the spectator's band is checked against the instance's minimum age and the room's audience when
  they ask to watch, and on every connection while the room is in its lobby;
- a refusal says `refused` or `audience`, exactly as for a player, and nobody else hears of it;
- an adults-only room has only adult spectators;
- in spaces for minors, only members of the space can watch (engine section 9);
- while a minor is seated, the game can't be broadcast through the streaming tools
  ([safety.md section 7](safety.md#7-minors)), so the truth-delayed level, which exists for
  streams, is closed.

How someone asks to watch a guest room, and who sees who is watching, are choices 3 and 4.

#### Choices

**Choice 1: where a host's prompts go.**

| Option                                                                                                             | For                                                                                       | Against                                                                          |
| ------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| **A. A `host` section** beside `table`, holding offered prompts that modules build from the public projection only | Leak-proof by construction, like a player's view; a new optional field, so no new version | Modules gain one more way to describe themselves                                 |
| **B. Host tools outside the prompts,** like the Narrator's forms                                                   | No change to the format                                                                   | Every screen builds its own host controls, and a new module's needs aren't shown |
| **C. No host prompts:** games without a Narrator run on timers and policies                                        | Nothing to build                                                                          | Nobody can pause, extend or close a vote, which accessibility needs (ADR 0005)   |

**Decided: A** (the owner, 2026-12-26). Building the host's prompts only from the public projection keeps the host's
"player's visibility and nothing more" true in the types, as a player's view already is.

**Choice 2: following a player, live or delayed.** A follower can't be seated, but could pass what
they see to someone who is. The player agreed, but their teammates didn't.

| Option                                      | For                                        | Against                                                 |
| ------------------------------------------- | ------------------------------------------ | ------------------------------------------------------- |
| **A. Live,** with the player's agreement    | Best for learning and watching a friend    | A follower can feed a seated player, at the team's cost |
| **B. Always delayed,** by the game's delay  | Nothing useful arrives in time to pass on  | Watching a friend feels distant                         |
| **C. The game chooses,** delayed by default | Private games among friends can allow live | One more setting                                        |

**Decided: C** (the owner, 2026-12-26).

**Choice 3: how someone asks to watch a guest room.** Guest rooms are joined by invite link
([ADR 0021](../adr/0021-online-rooms.md)), and reports and moderation weren't built then.

| Option                                                                           | For                                                         | Against                                                                      |
| -------------------------------------------------------------------------------- | ----------------------------------------------------------- | ---------------------------------------------------------------------------- |
| **A. The invite link,** with a choice to play or watch                           | One link                                                    | Anyone invited to play can watch instead, and pass the link on to watch      |
| **B. A separate watch link,** made by the Narrator or host, off by default       | Playing and watching are invited separately; easy to revoke | Two links to explain                                                         |
| **C. No spectators in guest rooms** until accounts, reports and moderation exist | Nothing new to moderate                                     | Nobody can try spectating, and the shared table display stays in person only |

**Decided: B** (the owner, 2026-12-26), at the public level only, and with no spectator chat until text chat has
reports.

**Choice 4: who sees who is watching.**

| Option                                                                                | For                                                                 | Against                                          |
| ------------------------------------------------------------------------------------- | ------------------------------------------------------------------- | ------------------------------------------------ |
| **A. Everyone sees spectators' names**                                                | Open, like a real room                                              | A minor watching is shown to strangers           |
| **B. The Narrator or host sees names; players see a count,** if the game shows counts | Whoever runs the room can remove someone; players aren't distracted | Players can't tell who is watching               |
| **C. Nobody sees names**                                                              | Most private                                                        | Nobody can remove a spectator who causes trouble |

**Decided: B** (the owner, 2026-12-26). Engine section 9 already lets a game show or hide the count.

## 2. Prompts

| Kind             | Asks                            | Werewolf examples                      |
| ---------------- | ------------------------------- | -------------------------------------- |
| `choose-seats`   | Pick between a least and a most | Night choices, the day vote, last shot |
| `choose-options` | Pick between a least and a most | The Narrator giving a seat its role    |
| `yes-no`         | Yes or no                       | A vote on one nominee                  |
| `acknowledge`    | "Got it"                        | Confirming you've seen your role       |
| `write`          | Words, up to a most             | None. The Narrator's note, in E7       |

Each prompt carries:

- an **id**, which the answer names;
- a **label** for its mechanic, such as `vote` or `last-shot`;
- its **wording**, as text keys;
- the **choices**, how many to pick, and whether passing is allowed; for `write`, the most
  characters;
- the **current answer**, and whether it can still change;
- a **suggested answer**, if one is filled in for the viewer, such as a random draw the Narrator may
  keep or change. It isn't given until it's sent, and the current answer, if there's one, is shown
  instead;
- who is **choosing together**, such as the werewolves, and who made the current choice;
- its **deadline**, if it has one;
- whether it's **asked** (the game is waiting for it) or **offered** (available, such as nominating,
  pausing or ending the phase).

A screen may draw a label it knows in a special way. For any other label it uses the general version
of the kind, so a new pack is playable with no new screen code.

**Answering.** A screen sends back the prompt's id and the answer. The authority finds the prompt,
turns the answer into the module's command and checks it again. An answer to a prompt that has
closed is refused. The Narrator answers for a seat by using the prompt in that seat's `you` section,
and the log records that the Narrator sent it.

**Writing** ([ADR 0025](../adr/0025-free-text-in-prompts.md)). A screen answers a `write` prompt
with the words. The authority keeps them outside the log and sends the module a reference, and the
prompt's answer as it stands becomes that reference. The in-person board keeps words in its saved
game and an online room in its own table, each for 30 days. An authority that can't keep words
refuses them with `text-not-kept`, and passing still counts.

- **Only the Narrator is asked to write.** The engine drops a `write` prompt a module offers a
  seat. Players writing, and the Narrator's words shown to a player online, are left to the chat, which has a report path (`TXT1`).
- Words must have something besides spaces in them, and at most the prompt's most characters.

**Rules that stop leaks:**

- Choices depend only on public facts and what the player already knows. A player killed earlier
  tonight stays a choice until the death is announced.
- A prompt id says nothing about hidden steps or other players' prompts.
- A refusal says nothing the player couldn't already know.
- A decoy prompt uses the same kinds, and looks the same across the table. The player it's shown to
  may know it's a decoy. Its answer is echoed back like any other, and does nothing.
- What locates a choice inside the game, such as which ability asked and how often it has fired,
  stays with the authority and is never part of a prompt id.
- A viewer is given the words of a stored text only if their own view or story lines mention it.

**Narrator tools outside the prompts.** Telling a player something of the Narrator's own choosing
and editing the state directly need forms of their own. The Narrator's screens build those and send
the command directly. A module that needs the Narrator's own words asks for them with `write`.

## 3. Updates

Screens receive messages. The in-person board gets them straight from the engine on the same device.
Online, they arrive over the room's connection.

```text
hello   screen → authority   format version, and the last step and edition it has, if any
view    authority → screen   format, edition, step, the whole view, new story log lines, the words
                             of the free text they mention
room    authority → screen   names, pronouns, who is connected, and when each deadline ends
answer  screen → authority   prompt id and answer, with the sender's own reference
reply   authority → screen   that reference: accepted, or refused with a reason
update  authority → screen   which side must update
```

- **A view is sent only when something changed for that viewer.** A message with nothing new would
  say that something hidden had happened.
- **Steps are counted for each viewer separately,** over the things that viewer could see. A shared
  count would have gaps that give hidden actions away. The engine's `ViewStep` already works this
  way.
- **Story log lines are only added to.** Each `view` carries the lines since the last one.
- **Free text:** each `view` carries the words of the stored texts its view and lines mention, and
  no others. A text that's no longer kept is left out, and the screen says so.
- **Reconnecting:** the screen says the last step it has, and gets the whole view and the lines it
  missed.
- **Corrections:** when a rewind changes lines a viewer already had, that viewer gets a new
  **edition** with every line. An edition is a random value, not a count. A viewer whose view and
  lines are unchanged receives nothing, so a rewind isn't given away.
- **Deadlines:** the engine knows lengths, not times ([engine section 5](engine.md#5-time)). The
  authority adds when each one ends, with its own current time so the screen can correct its clock.
- **"Reconnecting…"** follows the rules in
  [engine section 7](engine.md#7-disconnects-pauses-and-handover): delayed, and never shown during a
  private wake.

## 4. Versions

The format has one whole number, compared in `hello`.

- **These don't change the number:** a new optional field, prompt label, badge or text key. Screens
  ignore what they don't recognise.
- **These raise it:** removing or renaming something, changing what it means, or adding a prompt
  kind.
- **When the numbers differ, the older side updates** before it carries on.

Version 2 added the `write` prompt kind ([ADR 0025](../adr/0025-free-text-in-prompts.md)).

Saved games aren't affected. They store the log ([ADR 0006](../adr/0006-game-log.md)), never a view.

**What people see:**

| Who                                       | What happens                                                                                                                                     |
| ----------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| Anyone, when the old version still works  | It downloads in the background. "Update ready" shows outside games, and it switches on a tap or the next time the app opens.                     |
| A player whose app is too old             | "Updating, your seat is saved". The app reloads by itself and returns to the current table. Unsent text and notes are kept.                      |
| The Narrator, in person                   | "Update ready. Phones that need it will wait", with **Update now** and **Later**, suggested between phases. The game reopens from its saved log. |
| A phone waiting for the Narrator's device | "Ask the Narrator", as when the connection drops.                                                                                                |

With no internet, the board's app contains its own engine, so the two always match. The server holds
deadlines while it restarts, so nobody loses a turn.

**A warning before a planned update,** such as "Update in 10 minutes", lets a table finish its
phase ✓. The operator schedules it, 10 minutes ahead by default, and everyone online sees it, tables
in a game on the board and the player screens
([instances.md section 7](instances.md#7-updates-and-versions)).

## 5. Generated types

- The view and message types are Rust types. `ts-rs` generates the TypeScript from them.
- `ts-rs` is an optional feature used only while generating, so it isn't in the engine, the server
  or the app that ships.
- The generated files are committed in `packages/engine`, and CI fails if they're out of date.
- Whole numbers in these types are at most 32 bits, because `ts-rs` gives larger ones a type that
  doesn't match what JSON parsing returns.

## 6. Checked against Folk Werewolf

Each phase of the Folk Werewolf pack mapped against this format.
`crates/hushfire-games/tests/screens.rs` plays the same game by answering prompts.

| Phase         | Players see                                                      | The Narrator sees                                           |
| ------------- | ---------------------------------------------------------------- | ----------------------------------------------------------- |
| Setup         | The role list, then their role and "Got it"                      | Asked: each seat's role. Offered: re-deal, reveal           |
| Night         | Asked: choose a seat, together for the werewolves. Others: decoy | The checklist, each seat's prompts. Offered: close the slot |
| Morning       | Who died. The hunter is asked to choose a living seat or pass    | The same prompt, through the hunter's seat                  |
| Discussion    | The deadline                                                     | Offered: pause, extend, end the phase                       |
| Voting        | Asked: choose a living seat. Ballots and totals as cast          | Each seat's prompt, for counting hands. Offered: close      |
| End of a game | The winning team                                                 | The same, with the whole truth                              |

The last shot needs nothing of its own: it's `choose-seats` with passing allowed.

**The check found work the format depended on,** all built with it:

- **Direct edits** are promised for milestone 1
  ([engine section 6](engine.md#6-correcting-mistakes)), and had no input. It's `Input::Edit`.
- **Wording** for prompts and story lines, in `crates/hushfire-stdlib/i18n` and the pack.
- **Building a playable game from a compiled pack** lived in the scenario runner. It's in
  `crates/hushfire-games`, which the board and the server can share.

## Testing

- **The table is identical for every viewer** at every step of generated games.
- **A player's view depends only on their projection:** two games that look the same to a player
  give the same view, the same prompts and the same sequence of messages.
- **The Narrator's copy of a seat's `you`** equals what that seat receives.
- **Choices don't leak:** a hidden death never changes the choices offered.
- **Rewinds:** a viewer whose view and lines are unchanged receives nothing.
- **Reconnecting** at any step gives the same view and story log as never leaving.
- **Every open prompt can be answered:** each choice it offers is accepted, unless hidden state has
  to refuse it without saying why. Written words are left out until an authority can keep them.
- **Writing:** no seat is ever asked to write, on its own screen or in the Narrator's copy; written
  words are refused, and change nothing, until they can be kept; and each viewer is given the
  words of exactly the texts their own view mentions.
- **Sample screens** of each viewer's view through a whole Werewolf game, in `packages/engine`, are
  the snapshots. CI fails if they change without being committed.
- **Generated types** are up to date, and the samples type-check against them.
- **Viewers without a seat:** a public viewer's and an unseated host's views equal the public
  view at every step, a follower's equals the followed seat's with no answerable prompts, and a
  spectator's answer is refused at every level.

## Next steps

1. Measure message sizes in the online room against the target of about 1 MB per player per hour. ✓ They're about
   half of it ([testing.md](testing.md#load-tests)).
2. Build the update warning ([instances.md section 7](instances.md#7-updates-and-versions)). Done.
3. Build host prompts and spectators, as decided under [Viewers without a seat](#viewers-without-a-seat). Done.
