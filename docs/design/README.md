# Hushfire design

Status: **current.** This is the architecture and design specification for Hushfire. It's written
for contributors, explains how the system works and why, and points to the ADRs for individual
decisions. Guides for pack authors, operators and players are separate (see
[docs/README.md](../README.md)).

New decisions of weight become ADRs (see [docs/adr/README.md](../adr/README.md)), and a section
changes in the same pull request as the decision.

## Sections

| File                                                     | Covers                                                                                                            |
| -------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| This file                                                | Problem, goals and non-goals, principles, glossary, system map, milestones, decisions, open questions             |
| [game-coverage.md](game-coverage.md)                     | Game families we design for, their unique mechanics, and how we prove coverage                                    |
| [game-model.md](game-model.md)                           | Game-pack format, the ability language, player states, setups and dealing, scripting, versioning, who can publish |
| [engine.md](engine.md)                                   | Who runs the game (Narrator, host), events, projections, resolution order, timing, corrections, replay, retention |
| [table.md](table.md)                                     | Rooms, phases, channels and whispers, voice and Discord, in-person mode                                           |
| [voting.md](voting.md)                                   | Day votes and nominations in both styles, their settings, what each person sees, accessibility                    |
| [screen-format.md](screen-format.md)                     | What each screen receives, prompts, updates, versions, generated types                                            |
| [community.md](community.md)                             | Accounts, spaces, directory and listings, join requests, waitlists, history, creator tools                        |
| [safety.md](safety.md)                                   | Who owns the rules, age bands and audiences, policy engine, reports, moderation, voice, minors, audit log         |
| [instances.md](instances.md)                             | Whitelabelling, tenancy, configuration, hosting, cost targets                                                     |
| [testing.md](testing.md)                                 | The bar every change meets, scenario files, simulated players and load tests                                      |
| [accessibility-checklist.md](accessibility-checklist.md) | What a person tries with a screen reader and a keyboard before each release                                       |

Accessibility requirements are in [ADR 0005](../adr/0005-accessibility.md). The visual language
is the Hushfire brand guidelines (Hearthlight, with Paper Theatre for staged moments).

## Problem

Social deduction games (one side hidden among the rest, everyone talking their way to the truth)
are played by large groups, often run by a human Narrator, and depend on each player knowing
exactly what they should and nothing more. The tools for playing them don't serve that well:

- **Online Narrator-led play is stitched together** from voice chat, a separate board and several
  bots, with votes typed in by hand and key tools no longer maintained.
- **Narrators carry the bookkeeping:** night order, vote thresholds, who was told what. At least
  five recent in-person apps automate the same list, each for one game.
- **Automated apps are each locked to one game,** owned by one company, with public lobbies that
  players describe as toxic and moderation they don't trust.
- **Finding a game is hard.** Groups organise on Meetup and Discord sign-up channels, with no
  listings, waitlists or join requests built for these games.
- **Communities can't run their own place** with their own brand, rules and games, without
  writing it from scratch.

Hushfire is one open engine and platform for all of these: any game defined as data, run by rules
or by a Narrator, online or at a real table, on instances that communities run themselves.

## Goals and non-goals

**Goals**

- **Any social deduction game,** from folk Werewolf to games with misinformation and secret
  abilities, defined as data, with scripts for what data can't express
  ([game-coverage.md](game-coverage.md)).
- **Any level of automation,** from a phone that helps a Narrator at a real table to a fully
  automated online game, with every decision point able to go to a person or a rule.
- **Fair hidden information:** each player receives only what the rules let them know, enforced
  by the server and tested for every event.
- **Online and in person** on the same engine, with in-person play needing no internet.
- **Safe by default,** with moderation players can trust, and protections for minors that each
  instance can tighten or, within limits, adapt ([safety.md](safety.md)).
- **Communities own their place:** spaces inside an instance, or a whole branded instance, with
  no fork ([instances.md](instances.md)).
- **Accessible to everyone:** WCAG 2.2 AA plus selected AAA criteria, keyboard and screen reader
  play throughout ([ADR 0005](../adr/0005-accessibility.md)).
- **Cheap to run:** a hobby instance with voice on one machine for about €100 a month.

**Non-goals**

- **Recreating commercial games.** We build general mechanics with original names and wording
  (`CONTENT_POLICY.md`). Third-party content comes in only when its license allows
  ([ADR 0003](../adr/0003-third-party-content.md)).
- **Payments in the app,** for now. Paid listings link out; the supporter tier and ticketing are
  in the later pipeline (decision 9).
- **Ranked matchmaking queues.** Scheduled games and open listings come first, because split queues
  leave players waiting.
- **App store versions and async play at launch.** They're designed for and come later.
- **Telemetry.** An instance sends nothing to the project.

## Principles

These guide choices the sections don't settle. Each protects something that's costly to fix later.

1. **Projections, not state.** The server owns the game. A screen receives only what its player
   may know, and a leak is a security bug.
2. **A pure engine.** The rules engine is a pure function of the packs, the event log and a seed,
   so games replay exactly and run the same on a phone, in a browser and on the server.
3. **Suggest, don't decide, for the Narrator.** Where a person runs the game, the engine computes
   and proposes, and the Narrator has the final say.
4. **Configurable, with good defaults,** at the right level: pack, setup, live game; instance,
   space, group.
5. **The instance owns its brand and its rules.** Hushfire ships best practice, and only two
   safety rules are fixed: no accounts under 13, and blocks always work.
6. **Original content, general mechanics.** Implement the shape of a mechanic, never another
   game's names or text.
7. **Accessible and translatable from the first screen,** not added later.
8. **Cost is a design constraint,** checked by load tests rather than hoped for.

## Glossary

Game terms (pack, setup, role, ability, pattern, module, Narrator, host, decision, policy) are
defined in [game-model.md](game-model.md#terms). Platform terms:

| Term                 | Meaning                                                                                                                                                          |
| -------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Instance**         | One deployment of Hushfire, run by one operator, with its own brand and settings ([instances.md](instances.md)).                                                 |
| **Operator**         | Whoever runs an instance, and answers for it in law.                                                                                                             |
| **Space**            | A community's own area inside an instance, with its own moderators, members, rules and games ([community.md](community.md)).                                     |
| **Group**            | A smaller set of people inside a space, such as a regular game night.                                                                                            |
| **Room**             | Where one game is played online: its seats, channels and voice ([table.md](table.md)).                                                                           |
| **Seat**             | A place in a game. Players sit in seats, and a seat can change hands without the game changing.                                                                  |
| **Board**            | The Narrator's view of a game: every seat, role and choice, and what's due next.                                                                                 |
| **Authority**        | Whatever runs the game and holds its secrets: the server online, or the Narrator's device in person.                                                             |
| **Event log**        | The record of everything that happened in a game, from which its state is rebuilt ([ADR 0006](../adr/0006-game-log.md)).                                         |
| **Projection**       | What one person may know about a game, built from the event log. Screens receive projections, never the state.                                                   |
| **Wake**             | A seat's turn to act at night, in private. A night is split into **slots**, one per role in order.                                                               |
| **Release point**    | A fixed moment, such as dawn, when held results are delivered, so their timing gives nothing away ([engine.md section 4](engine.md#4-when-information-arrives)). |
| **The square**       | The room everyone shares in an online game, where the day's talk and votes happen.                                                                               |
| **The reveal**       | The end of a game, when everything hidden is shown, including every edit the Narrator made.                                                                      |
| **Game log**         | The plain-words story of a game ("Night falls"), as each person may see it, built from the event log. Screens call it the story.                                 |
| **Channel**          | A place to talk inside a room: everyone, a team, or a private line between two people.                                                                           |
| **Flagship**         | The project's own instance, which runs Hushfire's defaults ([instances.md section 10](instances.md#10-the-flagship)).                                            |
| **Folk Werewolf**    | The traditional party game of villagers and werewolves, free of any owner, and our first game.                                                                   |
| **Conformance pack** | An original pack written to exercise one family of games, proving the engine covers it ([game-coverage.md](game-coverage.md)).                                   |
| **Scenario**         | A readable test file: seats, actions, and what each person should and shouldn't see ([testing.md](testing.md)).                                                  |

## System map

```text
            packs (YAML)
                 │  hushfire-packs reads a folder or a zip, or the app's build includes them
                 │  hushfire-schema compiles them
                 ▼
  hushfire-engine ◄── hushfire-stdlib (night order, voting, setup)
       │  pure: packs + event log + seed → state and projections
       │
       ├── hushfire-games: playable games from compiled packs
       │        │
       │        ├── hushfire-board → WASM → packages/engine → apps/web (in person, offline)
       │        ├── hushfire-scenario: scenario files, live, rebuilt and re-run
       │        └── hushfire-server (axum): rooms, accounts, instance config
       │                 │  WebSocket: one projection per seat
       │                 ▼
       │             apps/web (online rooms), styled by packages/ui (Hearthlight)
       │
  Postgres (rooms, saved games, accounts, audit log) · Valkey (presence, rate limits, routing)
  LiveKit or Discord (voice) · email (sign-in)
```

- **Apache-2.0:** the engine, schema, standard library, games, packs, pack maker, board, scenario runner, simulated players and `packages/engine`. **AGPL-3.0:** everything else, including the server, the app and `packages/ui`. Code flows from Apache into AGPL, never
  back ([ADR 0002](../adr/0002-licensing-and-contributions.md)).
- **In person,** the Narrator's device is the authority and runs the board in WebAssembly, with
  no server.
- **Online,** the server is the authority, and each screen receives its seat's projection in the
  screen format ([screen-format.md](screen-format.md)).

## Milestones

Online play is designed in from milestone 1: every engine and protocol choice is tested against a
real online table from the start, and all of it can be run and tested locally.

1. **Engine, in-person mode and a basic online table.** One game played two ways: a Narrator's
   phone at a real table, or a text-only online room joined by invite link. No accounts or voice.
   The game is folk Werewolf, run by a Narrator (decision 12).
2. **Voice and automation.** Discord voice through a bot, self-hosted LiveKit audio, fully
   automated Werewolf and Mafia, accounts (email, passkeys, Discord), and space-level homebrew.
3. **Community.** Public directory, listings (including paid listings that link out), join
   requests, waitlists, trusted pack publishers, and a directory of published setups.
4. **Polish and scale.** Video, streaming tools, history and stats.

### Version 1

**Version 1 is all four milestones.** The milestones order the architecture and work. None of them
is a release on its own.

A public release also includes release builds and signing, the operator and player guides, the
safety tools in place before strangers meet, and the accessibility checks in
[ADR 0005](../adr/0005-accessibility.md). The later pipeline below isn't part of version 1.

### Later pipeline

Agreed as worth doing, not in the first pass:

- **Supporter tier on the flagship:** optional subscription with cosmetic perks only, through a
  merchant-of-record payment provider. Trigger: hosting costs outgrow donations.
- **Ticketed games:** creators sell seats in-app and the platform takes a cut. Needs payouts,
  identity checks for creators, refunds, disputes, tax handling and age gating. Listings carry a
  price field and a "paid" flag from day one so this isn't blocked.
- **Linking instances** so players on one can join games on another.
- **Hosted communities:** several branded communities served from one deployment
  ([instances.md section 2](instances.md#2-tenancy)).
- **A child mode** for under-13s, meeting child-privacy law
  ([safety.md](safety.md#2-ages-and-audiences)).
- **Computer players:** sensible simulated players for balance estimates, and practice games
  against them ([testing.md](testing.md#simulated-players)).
- **A report buffer for voice,** opt-in, saved only when someone reports
  ([safety.md section 6](safety.md#6-voice-and-video)).
- **Google and Apple sign-in**, if asked for.
- **Block editor** for homebrew: snap-together visual programming that generates sandboxed
  scripts, reviewed like any script (see [game-model.md](game-model.md)). The form builder
  (milestone 2) and rule builder (milestone 3) come first.
- **AI-assisted moderation** (classifiers), pluggable.
- **App store versions** of the web app (App Store and Google Play), including Sign in with Apple
  where store rules require it.
- **Async play**, forum-style with phases of hours or days: notifications, "while you were away"
  summaries, running vote counts, reminders to quiet players, and replacing inactive ones. The
  engine supports it from milestone 1.
- **Community translations** through a tool such as Weblate.
- **Discord Activity:** the game running inside a Discord call, with rooms and wakes in text
  (see [table.md](table.md)).
- **Tournaments with brackets**, and leagues with other ways of scoring.
- **Viewer predictions** for streams, with a leaderboard (see [table.md](table.md)).

## Decisions so far

Decisions of ADR weight get their own ADR when the relevant section is written.

1. **Docs by audience.** Contributors (`docs/design`, `docs/adr`), pack authors, operators, and
   players each get their own docs. Only the design doc is written ahead of code. The others are
   written with each feature, and a feature isn't done until its guide is updated.
2. **Milestones** as above, with online play in from milestone 1. Version 1 is all four, and
   Hushfire goes public when it's built.
3. **Cost-efficient by design.**
   - The server sends each player only the events they may see (about 1 MB per player-hour).
   - Clients run the same engine (WASM) for instant feedback, while the server stays authoritative.
   - Idle rooms are saved and use no resources.
   - The app tier keeps no state between requests.
   - Audio is the default and video is opt-in and low-resolution.
   - LiveKit is self-hosted.
   - Cost targets (games per core, memory per room, bandwidth per player-hour) are checked by load tests.
4. **Tenancy.**
   - One instance hosts many community spaces.
   - Fully branded instances are supported from day one.
   - Every record carries a tenant ID.
   - Linking instances is later.
5. **Adding games: three levels.**
   1. Setups are built in the app by Narrators.
   2. Roles built from existing patterns are data only.
   3. New mechanics use sandboxed Rhai scripts or new engine patterns.

   Pack files are validated against a schema generated from the Rust types.

6. **Who can publish (option D, a per-instance setting).**
   - Spaces create setups and data-only homebrew themselves.
   - Packs with scripts, or packs offered to every space, need operator review.
   - Trusted publishers can be granted the right to publish without waiting. Automated checks run
     on every upload, and the status can be revoked ([ADR 0146](../adr/0146-trusted-pack-publishers.md)).
   - Milestones 1–2 build the review path; milestone 3 adds publisher status.
7. **Accounts.**
   - Guests can join private, invite-only games, after the age screen.
   - Public play, spaces and homebrew require an account.
   - A guest can turn their session into an account.
   - In-person players need no account.
   - Sign-in is by email (one-time link or code), passkeys or Discord. Operators choose which are
     enabled.
8. **Name safety without false positives.**
   - Whole-word matching after undoing lookalike characters, leetspeak and spacing tricks.
   - Three outcomes: block (with the reason and a review option), allow and flag for a moderator,
     or allow.
   - Reclaimed identity words are allowed.
   - Names that impersonate a moderator or Narrator in the same space are blocked.
   - Names are locked while seated in a game.
   - Word lists are per language and configurable, with a stricter preset for minors' spaces.
   - Moderators can force a rename, with a reason and an appeal.
   - The checker is Hushfire's own ([ADR 0048](../adr/0048-name-and-text-checks.md)).
9. **Money: donations plus paid listings that link out.** No payments in the app. The project
   takes donations through a transparent host such as Open Collective or GitHub Sponsors. A
   listing can be marked paid and link to the creator's own ticket page, and minors' spaces can
   hide paid listings. The supporter tier and ticketing are in the later pipeline.
10. **Moderation on the flagship: start self-moderated, grow a team, open teen spaces later.**
    - Each space's own moderators handle warnings, mutes, kicks and space bans.
    - The operator is the backstop: instance-wide bans, appeals against space moderators, urgent
      and legal reports, and spaces whose moderators have gone quiet.
    - At launch, flagship public spaces are 13+ mixed or adults-only. Dedicated teen spaces stay
      switched off until a vetted volunteer team can respond quickly to reports about minors.
      Other instances can enable teens-only spaces after the safety checklist
      ([safety.md section 7](safety.md#7-minors)).
    - As the flagship grows, it recruits a small volunteer instance team, with safeguarding
      vetting (such as a UK DBS check) for anyone handling reports about minors, written
      guidelines, access limited to what each person needs, and audit oversight.
    - The tools are the same throughout: report queue, space and instance scopes, statements of
      reasons, appeals and the audit log.
11. **Platforms, languages and pace.**
    - A web app (PWA) only for now, installable and able to work offline for in-person mode. App
      store versions are in the later pipeline.
    - English at launch, built for translation from day one: all text in translation files,
      right-to-left layouts, per-language formatting, and per-language text in game packs.
      Community translations come later.
    - Real-time play first. The engine supports slow, forum-style games (phases of hours or days)
      from the start, and the full async experience is in the later pipeline.
12. **The first game and build order.**
    - The first game is folk Werewolf, run by a Narrator, with our own wording and five roles: a
      villager with no ability, a werewolf, a seer who checks one player each night, a protector who
      saves one player each night, and a hunter who takes someone with them when they die.
    - It barely uses false information, so the hard cases are tested by the sample abilities in the
      language spike ([game-model next steps](game-model.md#next-steps)).
    - The build starts with a complete game running in tests with no screens, proving who can see
      what. Next, the format of what a screen receives is agreed. Then the in-person board and the
      online room are built in parallel on that format.

## Open questions

None at the framing level. Each section raises its own as it's written.
