# The table

This section describes where a game is played:

- voice, text and video, and who hears and sees whom;
- rooms, whispers and private wakes;
- channels;
- Discord;
- the table screen and its views;
- the aids for Narrators and players;
- in-person play;
- streaming.

It's written for contributors. Read it with [engine.md](engine.md): rooms, channels and routing
are engine state, so they follow the same visibility rules as everything else. Mockups are in the
"Table screen" page of the UI concepts canvas.

## At a glance

- Everyone has **one voice and text connection** per game. The engine decides who hears, sees
  and reads whom, so moving between rooms is instant and undetectable.
- Rooms are **visible** (everyone sees who's inside) or **hidden** (Narrator wakes, night team
  chats), and have **doors**: open, knock (with "Just a moment") or closed.
- **Neighbour whispers** work like leaning over at a real table.
- **Channels come from the pack**, and the whole game is playable **text-only**.
- **Discord:** a voice bot in milestone 2, with private things kept to text at night. A Discord
  Activity comes later.
- The table has **several views of the same seats**: circle, row, grid or two sides, a list, and
  neighbour strips. They're reusable components.
- **In person**, the Narrator can use the app alone as a digital board, or each player chooses
  phone or no phone.
- **Video** is opt-in and configurable per room type, and never shows a hidden wake.
- **Almost everything here is a setting**, with the usual layering: the pack sets defaults and
  limits, the setup adjusts them, and the Narrator can change them live
  ([game-model section 6](game-model.md#6-automation-settings)).

## 1. Voice, text and routing

- Everyone stays connected to **one LiveKit room** for the whole game. The server routes audio,
  video and text, so each person receives only what they may hear, see or read.
- Moving between rooms changes nothing anyone else can detect, and switching is instant: there's
  no reconnecting.
- **The routing table is built by the engine** from game state, and has visibility tests like any
  projection. A routing bug is treated like a visibility bug.
- **Each player has two voice tracks,** one for the square and one for private talk, and the voice server gives
  the private one only to those in the talk ([ADR 0106](../adr/0106-two-tracks-each.md)).
- **Speaking indicators follow routing:** you only see someone speaking if you can hear them.
- **Personal audio mix:** each listener sets per-player volume, and how loud the background (the
  square, while in a room or whisper) is compared with the people they're talking to.
- LiveKit only sends each listener the tracks they may hear, so bandwidth matches separate rooms
  and stays within the self-hosting costs in [docs/operators/costs.md](../operators/costs.md).

## 2. Rooms, whispers and private wakes

Built so far: side rooms in writing, with all three doors, which the Narrator can close but not read
([ADR 0091](../adr/0091-side-rooms.md)). Calling everyone back gives them a warning, everyone can see who
has talked with whom, and a player can turn someone down for the game
([ADR 0092](../adr/0092-leaving-side-rooms.md)). Players can also whisper to a neighbour, once a setup or the
Narrator turns that on ([ADR 0093](../adr/0093-whispers.md)), and the Narrator can talk to several
players at once without anyone else being told ([ADR 0094](../adr/0094-private-talks.md)). A setup can limit
how often, how long and when players talk in private, and let the Narrator read it
([ADR 0095](../adr/0095-limits-on-private-talk.md)).

**Room types.** The pack and setup decide each room type's visibility:

- **Visible rooms** show their name and members to everyone, with a badge on members' seats (not
  colour alone). Rooms can have themed names ("The Mill") or numbers.
- **Hidden rooms** (Narrator wakes, night team chats) are invisible to others, and the player
  still appears in the square.

**Doors:**

| Door       | Joining                                                                                                                                                                        |
| ---------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| **Open**   | Walk in.                                                                                                                                                                       |
| **Knock**  | Members see "Kofi is knocking" with **Let in**, **Just a moment** and **Not now**. "Just a moment" keeps the knock queued, so anyone inside can let him in later with one tap. |
| **Closed** | Members only.                                                                                                                                                                  |

- **Starting a room:** select players and choose "Talk privately". This opens a room and invites
  them. The person who opened it can change the door.
- **Leaving:** "Back to the square" is always in the same place, and Alt and Q does the same ([ADR 0183](../adr/0183-at-the-online-table.md)).
- **Narrator controls:** "Everyone back to the square" (with a short warning), closing a room, and listening in if the setup allows it. They can also send one player back, or have one asked in.

**Private wakes.**

- The Narrator can pull a player into a hidden room, by voice or text, while the player still
  shows in the square and can keep following it.
- Several players can be woken at once.
- A wake must not show up anywhere others can see: presence, speaking or typing indicators, read
  receipts, "reconnecting…" notices, or timing. Each of these has a visibility test.
- At night, every player's experience has the same shape ([engine section 4](engine.md#4-when-information-arrives)).
- During the day, a player who suddenly stops talking can't be hidden completely, just as at a
  real table. Text wakes, or waking several players at once, reduce this.

**Neighbour whispers**, like leaning over at a real table:

- A player can whisper to the seat on either side while staying in the square. Whispers are written ([ADR 0093](../adr/0093-whispers.md)), and by voice they'd come later.
  The setup decides whether this is allowed, and whether "neighbour" means the adjacent seat or
  the adjacent living player.
- Whisperers hear the square, and the square doesn't hear them.
- An optional public notice ("Ana is whispering to Theo") is also a setting.
- Once there are voice whispers, one asks the neighbour to accept, unless they've chosen auto-accept, and captions label whispered speech.

**Whisper rules:**

- **Who:** living players by default. Whether dead players can whisper, with each other or with
  the living, is set by their player state
  ([game-model section 7a](game-model.md#7a-player-states-and-what-they-allow)). Spectators can
  never whisper with players. The Narrator can open a room with anyone.
- **Conversation history:** for visible rooms, a public panel of who talked with whom and for how
  long ("Day 2: Ana and Theo talked in The Mill, 3 minutes"). It comes with side rooms and has no setting of its own ([ADR 0092](../adr/0092-leaving-side-rooms.md)). Hidden rooms never appear.
- **The Narrator can't read or hear private conversations by default.** A setup can allow it,
  and then every player is told before the game starts.
- **Limits:** one room at a time per player, plus a neighbour whisper. Packs and setups can add
  rules such as "no private conversations during nominations", a number per day, or cooldowns.
- **Safety:**
  - Players can decline whispers and knocks from someone, and blocking stops both.
  - Reporting works inside any private conversation and attaches the text.
  - Private voice between a minor and an adult is off by default, leaving text, which can be
    reported. Spaces for minors can turn off private voice between all players
    ([safety.md section 6](safety.md#6-voice-and-video)).
  - Private voice is never recorded. Private text follows normal retention (30 days).
- **Accessibility:** knocks, invitations and whispers are announced to screen readers, and fully
  usable by keyboard.

## 3. Text channels

The whole game can be played text-only: for players without a microphone, Deaf and
hard-of-hearing players, async play, and text-first games.

- **Channels are defined by the pack and adjusted by the setup and live game.** Each channel
  states:
  - its members: everyone, a team, a role, a player state such as the dead, or a room;
  - when they can read and when they can write, per phase;
  - whether it's anonymous;
  - whether others can see that it exists.

  A setup or the Narrator can turn on a dead chat or turn off a team chat
  ([ADR 0090](../adr/0090-turning-channels-off.md)), but can't give one team's private channel to the other side. What decides who's in a channel, and
  the channels a pack has if it declares none, are in [ADR 0063](../adr/0063-text-chat.md): nobody is
  told of a channel they aren't in.

- **Every room has a text side.** Every voice room, wake and whisper has text too. Captions of what people say aloud are shown with voice, not in the chat ([ADR 0169](../adr/0169-live-captions.md)).
- **The game log** narrates events in plain words ("Night falls", "Theo was nominated by Ana").
  It drives screen-reader announcements and async catch-up, and each player sees their own
  projection of it.
- **Editing and deleting are set per channel or room type,** with setup defaults. For example, a
  30-second edit window marked "edited" in the square, and relaxed rules in private rooms. A
  deleted message leaves "message removed", and the original stays available to moderators for a
  report. Built so far: a minute to edit, in every channel ([ADR 0087](../adr/0087-editing-messages.md)).
- **Helpers:**
  - `@` seat mentions that highlight the seat;
  - "Claim a role", which posts a formatted claim and fills in everyone's claims tracker;
  - a small set of emoji reactions with accessible names;
  - slow mode and rate limits;
  - the Narrator can mute someone's text. They can still write to the Narrator.
- **Text checks:** messages in spaces for minors go through the same filter as names, and other
  spaces can turn it on.
- **Who can read a message is settled when it's sent** ([ADR 0064](../adr/0064-chat-in-rooms.md)). Someone who joins a
  channel later doesn't see what was said before, and nothing tells anyone that a message they can't read exists.
- **The room has a channel of its own** for the lobby and after a game. In-person games have no chat.

## 4. Discord

| When             | What                                        |
| ---------------- | ------------------------------------------- |
| From milestone 1 | Game links that can be shared in Discord    |
| Milestone 2      | Discord sign-in and the voice bot           |
| Later pipeline   | A Discord Activity (the game inside a call) |

**The voice bot:**

- **Day:** the square is a Discord voice channel, and visible rooms are extra channels that the
  bot moves people between. Knocks and "Just a moment" work through the app or bot buttons.
- **Night:** anything private is text only. The bot moves everyone into a night channel where nobody can speak, and server-mutes the server's owner and administrators, whom a channel can't silence ([ADR 0111](../adr/0111-discord-voice-bot.md)). Wakes, prompts and team chats happen in the app or the bot's private
  messages. At dawn it unmutes everyone and returns them to the square.
- **Neighbour whispers** are text-only in Discord mode.
- **Extras:**
  - slash commands to start a game;
  - listings posted to a channel;
  - phase announcements and "back to the square" calls;
  - a Discord role for everyone seated.
- **Permissions:** the bot needs "move members" and "mute members", granted by the server owner.
- **What Discord can't hide:** it shows who is in which voice channel, so anything hidden stays
  in text. The Narrator's screen and players' private information never appear in shared
  channels.

**The Activity** (later): the game runs inside a Discord call. Discord's voice is a single
channel, so rooms and wakes are text.

## 5. The table screen

- **The pack chooses the table's shape:**
  - a circle, where seating matters;
  - a row;
  - a grid of cards, where seating doesn't matter;
  - two sides, for team games.

  The setup can change the shape where the pack allows.

- **Circle and list are two views of the same seats,** switched with one tap. Badges, rooms and
  notes appear in both. The list runs clockwise from you, so neighbours stay obvious.
- **Defaults:** the shaped view on larger screens, and on phones up to about 15 players. The list
  above that, and for screen-reader users ([ADR 0005](../adr/0005-accessibility.md)).
- **Focused views for phones** (built, as the "Nearby" view and "Pin to the top"):
  - **Around me:** your left and right neighbours, plus the nearest living neighbour on each side
    when that's a different player;
  - **Around a player:** the same strip for anyone you pick;
  - **Pinned players** at the top of the screen.
- **Seats:** on phones the circle can be zoomed and panned. Tapping a seat opens a sheet with the
  player's details (including pronouns, if shared), your notes, and actions: whisper, nominate,
  mark as suspected.
- **Layout:** the phase banner and timer at the top, your role card one tap away, and chat, rooms
  and notes in drawers on phones and side panels on desktop.
- **Focus mode:** on a phone, a prompt the game is waiting for (night action, vote) takes over the
  screen with large targets, then gets out of the way. It waits for anyone writing a note, and a
  setting turns it off.
- **Player states are shown in words** ("Dead · 1 vote left"), never by appearance alone.
- **Views are reusable components over one table view model.**
  - Every view (shapes, list, strips, rooms, Narrator layouts, streaming overlays) reads the
    same model, built from the viewer's projection, and is registered by name. The model is the
    view in [screen-format.md](screen-format.md).
  - Adding a view doesn't touch the engine or the other views.
  - Views live in the design system with their accessibility checks.

## 6. Aids for Narrators and players

**"What they know"** is for the Narrator and co-Narrators only. It has a view per player and
one for the whole table:

- **Mechanical knowledge** from the knowledge layer: everything the player has been told, in
  order, each item marked true or false with the reason.
- **Narrator notes:** free text and quick tags for what each player probably suspects or
  believes, plus notes on the game as a whole.
- **Consistency hints:** for example, a player has been told two things that can't both be true,
  or an answer would contradict what they already know.

**Player notes** are private, even from the Narrator, and stay on the player's device
([ADR 0097](../adr/0097-notes-stay-on-the-device.md)):

- free text, per player and for the game;
- marking seats with a role or team as **suspected** or **confirmed**, shown on your own view of
  the table;
- a claims tracker.

At game end a player can choose to include their notes in the reveal. Shared text goes through the
usual checks.

**Aids are settings:** notes, and tracking claims. A "no notes" group turns notes off. In person, that only covers the
app.

## 7. In person

The Narrator's device runs the game and keeps going offline
([engine section 2](engine.md#2-who-runs-the-game)). Players' phones reach it through the server,
so they need a connection. Without one, phones show "Ask the Narrator" and the table plays in
**Narrator only** mode until it returns. How phones are used:

- **Narrator only:** no player devices at all. The app is a digital board and reminder tool.
- **Mixed:** each player chooses **phone** or **no phone** when joining, and can change any time.
  The Narrator handles no-phone players by hand, prompted by the app.
  - The Narrator chooses what phones are used for: role reveal, choosing what roles do, information, and
    voting. It's the same for every phone, so what one leaves out says nothing about its player. What's
    dealt, and what players learn about themselves, counts as role reveal.
  - Voting can be on phones, or hands up with the Narrator tapping each hand.
- **Phones at night** apply the engine's timing rules to the physical room:
  - every phone buzzes, dims and prompts at the same moment;
  - players with nothing to do get a **decoy prompt**, so tapping isn't a tell (the answer is
    discarded, or kept privately as a fun stat for the reveal);
  - a dim night screen, and vibration can be turned off.

**The Narrator's toolkit:**

- joining by QR code, with no account needed;
- dragging seats to match where people actually sit;
- a board view with markers as draggable tokens;
- a night checklist with step-by-step prompts, the planning step, and "What they know";
- full-screen **show cards** to turn towards a player ("You are the Watchman");
- vote counting: go round the circle, tap each raised hand, and the app does the maths;
- an optional **shared table display** on a TV or tablet, showing the public spectator view;
- printable token sheets, with a pack's art where an operator installed it ([ADR 0109](../adr/0109-pack-pictures.md));
- large print and read-aloud prompts for dim rooms.

**The role sheet** replaces printouts. It's the setup's role list with what each role does, and
anyone at the table can open it on their own phone:

- **What it shows:** every role on the role list, grouped by team or category in the pack's order,
  with its card text and the exact text one tap away
  ([game-model section 9](game-model.md#9-rules-text)).
  Where nights are ordered, it also shows the published night order, for the first night and for
  the nights after. The rules the setup shows everyone, such as interaction rules, follow it
  (research 08, E11; [ADR 0031](../adr/0031-setups-add-to-the-plan.md)). The setup's drop-in
  roles, for players who join mid-game, come in a group of their own after the others, and the
  night order includes them ([ADR 0034](../adr/0034-drop-in-roles.md)).
- **Public facts only.** The role list and night order are already in every viewer's `table`
  ([screen-format section 1](screen-format.md#1-the-view)), so the sheet shows nothing that isn't
  public. It never marks which roles are in play.
- **Opening it:** from the setup's page before a game; from the table during one; and at a real
  table by the game's QR code without taking a seat, so a player who isn't using their phone to
  play can still read it. It works offline once opened, as the board does.
- **Printing:** a print layout, which the browser also saves as a PDF, so no PDF library is
  needed. A Narrator can print sheets for the table, with large print as an option, and a
  Narrator's copy that adds each night step's prompts. Art is included only from packs an
  operator installed, as for token sheets.

## 8. Video (milestone 4)

Video costs much more to host than audio, so it comes late. The design allows for it now,
because video can leak hidden information in ways audio can't. Cameras in the square are built
([ADR 0157](../adr/0157-cameras.md)). So are cameras in side rooms ([ADR 0164](../adr/0164-cameras-in-side-rooms.md)). Whoever leads the room chooses both. A setup can turn them off in either, or pause every camera together ([ADR 0183](../adr/0183-at-the-online-table.md)). Whispers to a neighbour are written, so two players who want to see each other go into a side room.

- **Configurable per room type and phase.** The setup chooses where video is allowed: the square,
  visible rooms, whispers, or none. For example, a group can have no video in the square, but
  video when two players whisper. Operators can turn video off for their whole instance.
- **Cameras are always opt-in** for each player.
- **Video follows routing:** you see a camera only where you could hear that player.
- **In the circle,** each seat's avatar becomes a small round video tile. Anyone can pin a player
  to see them larger, or have no video in the seats, which is how it starts for someone who has
  asked for less motion.
- **Cost control:** small, low-resolution tiles. The full-size stream goes only to people who
  have pinned that player, and a camera uses no bandwidth while it's off.
- **Never recorded.** Background blur runs on the player's device.
- **Hidden wakes stay hidden:**
  - During the day, hidden conversations become text-only for players on camera, by default.
  - Alternatively, a setup can pause every camera together whenever someone enters a hidden room.
  - At night, all cameras switch to a "sleeping" state together, and wake together at dawn.
- **Safety:** in spaces for minors, video is off by default, and turning it on is an
  operator-level decision. The flagship keeps video to adults-only spaces
  ([safety.md section 6](safety.md#6-voice-and-video)). Players can hide someone's camera for
  themselves, and reports work as for voice.
- **Accessibility:** even where video is off, the Narrator can allow a player to sign on
  camera, with their video pinned for everyone. Captions keep working alongside video.

## 9. Streaming

Every overlay and link is a spectator projection ([engine section 9](engine.md#9-spectators)),
so the visibility tests cover it. All of these are kept for now; viewer predictions are low
priority.

- **Setup:**
  - overlay widgets as transparent browser sources: seat circle, votes, timer, phase banner,
    speaking ring;
  - **delay-locked overlays** that match the streamer's own stream delay, so picture and voice
    line up;
  - a one-click OBS scene collection;
  - **streamer-safe mode,** which covers invite links, DMs, account details and private screens until
    they're asked for ([ADR 0163](../adr/0163-covering-whats-private-on-a-stream.md));
  - players streaming their own view, with their role hidden or delayed.
- **During the game:**
  - irony badges on the delayed truth view, comparing claims with the truth: lying, misinformed,
    or right without knowing it;
  - animated night recap cards at dawn;
  - the end-of-game reveal staged for stream;
  - a commentator role that can pin, highlight and sketch on the seat circle;
  - a chat bot (`!role`, `!rules`, `!alive`);
  - a viewers' board link with the delayed truth view;
  - a live captions overlay with large-text and high-contrast themes;
  - optional sound stingers;
  - viewer predictions with a leaderboard (low priority; off in spaces for minors).
- **After the game:**
  - chapter and stream markers generated from the log;
  - shareable replays with a timeline, switching between any player's view and the truth;
  - highlight suggestions for clips.
- **Community:** a "live now" badge and stream link in the directory. Overlays use the streamer's
  colours, within the contrast checks, or the instance theme.
- **Streaming is free.** The docs state plainly that streaming, recording and monetising games
  played on Hushfire needs no permission or fee from the project. Pack licences are separate, and
  a pack can say what it allows.

## Testing

- **Routing:** for generated games, each person receives audio, video and text only from the
  rooms and channels the engine allows them, in every phase.
- **Hidden rooms:** a wake leaves no trace in what others receive. That covers presence, speaking
  and typing indicators, "reconnecting…" notices, the conversation history, and video.
- **Channels:** each channel's read and write rules hold for every player state and phase.
- **Phones at night (in person):** every phone receives the same sequence of prompts and buzzes,
  whatever the hidden state.
- **Accessibility:** `axe-core` and keyboard and screen-reader checks on every view, including
  knock sheets, focus-mode prompts and the list view.

## Next steps

1. Build the table view model and the circle and list views with the engine spike, so projections
   and views are tested together from the start. Done (`M1-4`).
2. Prototype routing on LiveKit. Done: see [ADR 0106](../adr/0106-two-tracks-each.md).
3. Motion and interaction prototypes for knocks, wakes, night falling and the reveal, in the
   Hearthlight direction, with their reduced-motion versions.
4. ADRs for this section are done: [one routed connection per game](../adr/0015-one-routed-connection.md)
   and [pack-defined channels](../adr/0016-pack-defined-channels.md).
