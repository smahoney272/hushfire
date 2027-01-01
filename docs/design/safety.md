# Safety

This section describes how Hushfire keeps people safe across the platform:

- who owns the safety rules;
- age bands, the age screen and audience ratings;
- the policy engine that makes every safety check;
- reports;
- moderation queues, actions and appeals;
- voice and video;
- protections for minors;
- the audit log.

It's written for contributors. Read it with the [design overview](README.md#decisions-so-far),
which settles accounts (decision 7), name safety (8) and the moderation structure (10), and with
[community.md](community.md), which says where these rules apply: joining a game
([section 4](community.md#4-joining-a-game)), blocks and direct messages
([section 7](community.md#7-social)). Retention is in
[engine.md section 8](engine.md#8-storage-and-retention).

**This isn't legal advice.** The laws in this area change often. Each instance operator is the
provider these laws bind, and should get advice for their own jurisdiction.

## At a glance

- **Each instance owns its safety rules.** Hushfire ships best-practice defaults and the flagship
  runs them as they are. Operators can make any rule stricter or looser, with guard rails and a
  public page listing where they differ. Only two things are fixed: **no under-13 accounts**, and
  **blocks always work**.
- **Four age bands:** under 13 (blocked), 13–15, 16–17 and 18+, from a neutral age screen.
  Declared age is enough at launch.
- **Spaces are rated** adults only, mixed 13+ or teens only, and rooms inherit the rating.
- **One policy engine on the server** makes every safety check, from typed settings at each
  level. Below the instance, settings can only get stricter.
- **Anyone can report**, in two clicks, from anywhere. Evidence is a fixed snapshot of what the
  reporter could see, so reports never leak hidden game state.
- **Moderation** runs through a queue at each level, with statements of reasons, appeals and
  response targets.
- **Voice is never recorded by default**, and captions are never stored.
- **Minors** can't be contacted one-to-one by adults outside games, aren't discoverable, and talk
  privately with adults only in text inside games.
- **An append-only audit log** records what moderators and operators do, and who reads it.

## 1. Who owns the rules

These laws bind whoever operates a service, and under
[ADR 0004](../adr/0004-whitelabel-instances.md) that's each instance operator. Operators know their
own countries' rules, which differ widely and keep changing, so Hushfire doesn't fix one view of
them in code.

- **Hushfire ships best-practice defaults.** The flagship runs them as they are. Every rule in
  this section is one of these defaults unless it says otherwise.
- **An instance operator can make any safety setting stricter or looser.**
- **Two things stay fixed for everyone:**
  - **No under-13 accounts.** Hushfire has no child mode, parental consent or child-privacy
    handling, so it can't support them. An instance can raise its minimum age. Going below 13
    waits for a real child mode, in the later pipeline.
  - **Blocks always work** ([ADR 0047](../adr/0047-blocks-between-accounts.md)). A block is a
    person's own protection, not an operator's policy.
- **Loosening a protection has guard rails.** Only the instance operator can do it, never a space
  admin. The screen says what the change exposes and asks for confirmation, and the change goes
  in the audit log.
- **Each instance has a public "Safety settings" page** ✓
  ([ADR 0051](../adr/0051-safety-settings-page.md)), generated automatically, listing where
  it departs from Hushfire's defaults. Players and parents can see what they're joining, and
  operators answer for their own choices.
- **Below the instance, settings can only get stricter.** Each space and group can tighten what
  the level above set, never loosen it. This differs on purpose from the general rule in
  [community.md](community.md), where the level above chooses what may be overridden: the freedom
  to loosen safety belongs to the operator, who carries the responsibility.
- **Presets** give operators a starting point: "Flagship defaults", "Adults-only community" and
  "Strict, for minors". Country presets, such as a UK under-16 mode, can be applied or ignored,
  and only ever make things stricter.

## 2. Ages and audiences

### Age bands

There are four: **under 13** (blocked), **13–15**, **16–17** and **18+**. The split at 16 matches
the UK rules due in Spring 2027, which restrict stranger contact for under-16s and turn it off by
default for 16–17s, so meeting them needs no change to the data.

### The age screen

- **It gives no hint.** It asks for month and year of birth, with no default and no sign of where
  the cut-off is, rather than a yes/no question that gives the right answer away.
- **Only the band is used.** Month and year are kept only so the band rolls over on a birthday,
  and are never shown. The record also says how the age was given, declared or checked, so
  stronger checks can be added later without changing the data.
- **An under-13 gets a neutral refusal,** with no "come back when you're older", and that device
  can't try again for a day. That's a speed bump, and the docs say so.
- **Guests answer the same screen** before opening or joining a room. A guest's band belongs to
  their seat in that room and is deleted with the room. Only the band is kept for a guest, not the
  month and year ([ADR 0022](../adr/0022-guest-ages-and-room-audiences.md)).
- **Changing an age:** moving to a younger band is immediate. Moving to an older one needs a moderator or a stronger age check, so a 15-year-old can't become 18 to reach an adults-only space. The person is told what follows before they send it, and whoever turns out to be too young for the instance has their account closed ([ADR 0174](../adr/0174-correcting-an-age.md)).
- **A declared age is enough at launch,** for mixed and adults-only spaces alike. A space can
  require a checked age once pluggable checking services exist, such as face estimation or the EU
  age-check app. This is a deliberate trade-off: EU guidance doesn't treat self-declaration as
  robust, but requiring a paid check from day one would shut out small volunteer-run instances.

### Audience ratings

Every space has a rating, and its rooms inherit it.

| Rating          | Who can join                             | Notes                                                               |
| --------------- | ---------------------------------------- | ------------------------------------------------------------------- |
| **Adults only** | 18+                                      |                                                                     |
| **Mixed 13+**   | 13–15, 16–17 and 18+                     | Minors keep their protections wherever they are (section 7).        |
| **Teens only**  | 13–17, plus the vetted adults who run it | For spaces. Off unless the instance turns it on, after a checklist. |

- **The instance chooses which ratings it offers,** and can raise its minimum age, for example to
  16 where that's the age of digital consent, or to 18 for an adults-only instance.
- **Private rooms,** which anyone with the link can join, are mixed 13+ by
  default. Whoever opens the room can make it adults-only. A room's rating is set when it opens and
  doesn't change, so nobody is ever moved out in a way that shows their age.
- **The band is checked on every way in:** a join request, an invite link, and taking a seat.
- **In-person play** on one device needs no account or age screen.

## 3. The policy engine

Every safety check goes through **one engine on the server**. If each feature made its own check,
they'd drift apart, and one missed check would be a hole.

- **What it decides:** joining and taking a seat; table chat, team chat and whispers; direct
  messages; friend and follow requests; listening to and publishing voice; video; join requests;
  appearing in listings and suggestions; and who can see a profile.
- **What it reads:**
  - the person acting: band, how their age was given, account age and roles;
  - the other person, if there is one: band, and whether either has blocked the other;
  - the place: instance, space, group and room, with its audience rating and settings;
  - a rough country.
- **What it answers:** allow, refuse, or allow in a safer form, such as a stranger's message going
  to a request inbox.
- **It runs only on the server.** Screens are told what's allowed so they can hide what isn't, but
  they're never trusted. In-person mode doesn't use it.
- **Rules are typed settings for each action at each level,** such as "Direct messages: everyone,
  members only, friends only or off", rather than a rule language. Volunteers can read them, and
  every combination can be tested.
- **Country:** the instance sets a default, and each account can carry its own rough country,
  worked out once from the connection at sign-up and correctable by its owner. The address isn't kept. Operators choose which countries are stricter and in what, and between two people both countries' settings hold
  ([ADR 0175](../adr/0175-stricter-settings-by-country.md)).
- **Saying no:** a refusal says which rule applied and at what level, such as "This space doesn't
  allow direct messages", but never reveals anything private: not someone's age, and not that
  they've blocked you. Those get a plain "You can't send this."
- **Falling back from voice to text gives no reason,** since the reason would be someone's age. The
  screen says only that voice isn't available here.
- **Changes apply to new joins and actions at once.** Games already running keep their audience
  until they end, and a moderator can end one early. Every change to a safety setting goes in the
  audit log.

### The settings

`crates/hushfire-server/src/safety` holds the engine and its settings. Each is listed from the
loosest value to the strictest, and a space or group can only move it to the right.

| Setting                                             | Values                                       | Flagship        | Adults-only     | Strict, for minors |
| --------------------------------------------------- | -------------------------------------------- | --------------- | --------------- | ------------------ |
| Minimum age                                         | 13, 16, 18                                   | 13              | 18              | 13                 |
| Audiences rooms can have                            | Any of the ratings in section 2              | Mixed, adults   | Adults          | Mixed, adults      |
| Direct messages                                     | Everyone, members, friends, off              | Members         | Members         | Friends            |
| Friend requests                                     | Everyone, members, off                       | Everyone        | Everyone        | Members            |
| Contact between minors and adults, outside games    | Allowed, off                                 | Off             | Off             | Off                |
| Contact between minors and strangers, outside games | Allowed, off                                 | Off             | Off             | Off                |
| Suggesting minors to others                         | Allowed, off                                 | Off             | Off             | Off                |
| Who sees a minor's profile                          | Everyone, members                            | Members         | Members         | Members            |
| Private voice in a game                             | Everyone, not between minors and adults, off | Not across ages | Not across ages | Off                |
| Account age before talking in a listed game         | Hours                                        | 24              | 24              | 72                 |
| Video                                               | Everywhere, adults-only rooms, off           | Adults-only     | Adults-only     | Off                |
| Photos on profiles                                  | Everywhere, adults-only places, off          | Everywhere      | Everywhere      | Adults-only places |
| Listed games that cost money, where minors can join | Allowed, off                                 | Allowed         | Allowed         | Off                |
| Who can be staff in a teens-only space              | Vetted adults, any adult                     | Vetted          | Vetted          | Vetted             |
| Words names can't have                              | Standard, strict                             | Standard        | Standard        | Strict             |
| Links, in chat minors read and in minors' messages  | Allowed, off                                 | Off             | Off             | Off                |
| Broadcasting a game with a minor seated             | Allowed, off                                 | Off             | Off             | Off                |
| Showing a minor's game history                      | Allowed, off                                 | Off             | Off             | Off                |
| Protective hold on child-safety reports             | Off, on                                      | On              | On              | On                 |

"Members" means friends and people in a space they share. With direct messages open to everyone, a
stranger's message waits in a request inbox ([ADR 0135](../adr/0135-direct-messages.md)). A moderator, acting as one, can message anyone who
hasn't blocked them ([ADR 0141](../adr/0141-writing-as-moderators.md)).

**They're kept in the database,** in `safety_settings`, a row for each time they were set. The
instance file starts them ([instances.md section 3](instances.md#3-configuration)).

- **Every change is in the audit log** as `safety-changed`, an entry for each setting with what it
  was, what it is and whether that loosened it. A first start logs where the file departs from
  Hushfire's defaults.
- **Loosening has to be confirmed.** Without that, the change is refused, naming the settings it
  would loosen, for the screen to explain.
- **Two people changing them at once clash,** and the second is asked to look again.
- **They're read for each decision:** opening or joining a room, starting a game, going back to the
  lobby and making an account. So a change applies at once, on every server. If they can't be read,
  the answer is no.

## 4. Reports

### What can be reported

- a person: their name, pronouns, picture or behaviour;
- a message in any channel the reporter could see: table chat, team chat, whispers or direct
  messages;
- something said in voice. Nothing is recorded (section 6), so the report carries the time, the
  phase, who was speaking and the reporter's description;
- a listing, space or group;
- what someone wrote when they asked for a seat in a listed game, by whoever runs it;
- a pack or setup: offensive content, a copy of a commercial game, or a harmful script;
- a shared recap or story.

A shared recap has no Report button of its own, because it holds nothing anyone wrote: seats have numbers, and there's no note. A report of one can go through `/report`.

### Categories

- abuse of a real person, as opposed to in-character play;
- identity-based harassment, named explicitly: slurs, misgendering or deadnaming, and threats to
  out or dox someone;
- child safety: sexual content involving minors, or an adult seeking contact with a minor
  (**urgent**);
- threats of real harm, or of self-harm (**urgent**);
- intimate images shared without consent (**urgent**, with a 48-hour removal clock);
- spam, scams and impersonation;
- cheating: sharing hidden information outside the game, collusion, or one player on several
  accounts;
- an underage player;
- copyright or the content policy, for packs;
- other.

The form says plainly that lying and accusing in character is the game: "I'll kill you tonight"
is a strategy, not a threat.

### How to report

- **Two clicks from anywhere,** including mid-game: a name or a message, then **Report**. Blocking
  and leaving are offered in the same flow.
- **Guests can report,** since guest rooms are where they play.
- **People without an account can report** through a web form on the instance, for intimate
  images, legal notices and outside complaints. It's at `/report`, linked from every page.

### Evidence

- **A snapshot that can't be changed** is taken when the report is made: the reported item, the 20
  messages before it and 5 after in the same channel, any others the reporter ticks (not built), who, when,
  which room, game and phase, and names as they appeared then, linked to accounts so a rename
  doesn't break the report.
- **It's kept as long as the report needs it,** past the usual 30-day chat clean-up.

### Hidden game state

Evidence from a live game is full of secrets, so:

- **a reporter's evidence holds only what they could see;**
- **nobody learns who reported them;**
- **a moderator seated in the game doesn't see its reports while it runs;**
- **moderators see the reporter's evidence, and can ask for the full game record** with a reason
  that goes in the audit log. It opens once the game has ended, or at once for urgent categories.

### After a report

- **The reporter hears that it was received,** and later what was decided: action or no action,
  with a short reason.
- **Many reports from one game about one player become one case,** so a mass report after a heated
  vote reads as one situation.
- **Routing:** most reports go to the space's moderators. Urgent categories go straight to the
  operator's priority queue, and so does a report about someone who moderates the space, or one nobody there
  could handle because they were all in the game.

## 5. Moderation

Built for the instance's own team ([ADR 0046](../adr/0046-cases-statements-and-appeals.md)): the
queue, cases, notes, warnings, removing someone from a room, bans, locking a room, statements and
appeals. Spaces and groups have queues of their own
([ADR 0056](../adr/0056-queues-for-spaces-and-groups.md)), and their moderators can ban someone from them
([ADR 0057](../adr/0057-bans-and-appeals-in-spaces.md)). Reporting a message, removing it and muting someone in chat came with chat
([ADR 0065](../adr/0065-moderating-chat.md)). Hiding a listing came with the directory ([ADR 0113](../adr/0113-public-listings.md)). Forced
renames came with the name check ([ADR 0048](../adr/0048-name-and-text-checks.md)), and the protective
hold with the protections for minors ([ADR 0049](../adr/0049-protections-for-minors.md)).

### Queues

- **Each level has a queue.** Group reports go to group moderators, and the space's moderators can
  see them. Space reports go to the space's moderators. The instance queue goes to the operator and
  their team, with a priority lane for urgent categories.
- **Cases move up.** Moderators can pass a case up a level, and the operator can take over any
  case. A space case nobody claims within 72 hours moves to the instance queue, which is how
  moderators who've gone quiet are covered.

### Triage

- **A case shows** the evidence, related reports grouped together, the reporter's description, the
  reported person's history at that level (past actions, and past reports with dismissed ones
  marked) and private moderator notes.
- **A moderator claims a case before acting,** so two people don't act at once.
- **Moderators can't handle cases about themselves:** not as the reporter, the person reported, or
  a player seated in that game.

### Actions

- **For people,** from lightest to heaviest: a private note, a warning, a timed mute (chat or
  voice), removing voice, removing someone from a game, a timed ban and a permanent ban. Each is
  given at a stated level: room, group, space or instance.
- **For content:** remove a message, hide a listing, unpublish a pack, or force a rename (overview
  decision 8).
- **Live, during a game:** mute someone, remove them, or lock the room.
- **A protective hold on urgent child-safety reports.** While the report is reviewed, the
  reported adult can't send direct messages or friend requests to minors. They can still play, so
  a false report costs them little, while a real one is contained at once. It's on by default. It
  ends when the case closes, or sooner if a moderator ends it or an appeal succeeds. It's for
  accounts, since guests have no messages or friends.

### Handing a case over

- **An operator can hold a case,** which keeps it whatever its age. A copy of the account's details is kept
  with it, even if the account is deleted, until the hold ends
  ([ADR 0052](../adr/0052-handing-a-case-over.md)).
- **An operator can download a case** as one file, for the police or a reporting centre, and record whom it
  was reported to, when and the reference number. Moderators can't, and aren't shown that it was
  reported.

### Statements of reasons

- **Everyone affected by an action is told,** except for a private note: what was done, to what,
  at which level and for how long; which rule it was under, linked; whether an automatic check was
  involved, such as the name check; and how to appeal.
- **Templates** for each rule go through translation like all other text, and an operator can put their own in their place, for a rule or for one action under it. Moderators start from them and change them to fit ([ADR 0176](../adr/0176-statement-words-and-transparency-counts.md)).
- **Guests are told on screen at once,** since they have no account or email.

### Appeals

- **Anyone can appeal for at least six months,** the minimum the EU's DSA sets.
- **Someone other than the original moderator decides,** and gives reasons.
- **The first appeal is heard within the space,** by another moderator or an admin. For a space
  ban or anything heavier, the person can appeal once more to the operator.

### Response targets

| What                                   | Target                                                                                                                                          |
| -------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| Urgent: child safety, threats          | First look within 24 hours. Evidence is kept for a year, with [a runbook](../operators/child-safety.md) for reporting to NCMEC or the UK's NCA. |
| Intimate images shared without consent | Removed within 48 hours, as the law requires, along with known copies.                                                                          |
| Everything else                        | Claimed within 72 hours, or the case moves up to the instance.                                                                                  |
| Appeals                                | Decided within 14 days.                                                                                                                         |

The operator's dashboard shows how old each queue is, and the console has counts for a transparency report: what was closed, done, appealed and reported to the authorities in each month that has ended ([ADR 0176](../adr/0176-statement-words-and-transparency-counts.md)).

## 6. Voice and video

[table.md](table.md) already settles routing, that private voice and video are never recorded,
that the Narrator can't hear private conversations unless the setup says so, and that players can
hide someone's camera.

### Every player can

- mute anyone for themselves, with per-person volume;
- block someone. The server enforces it by cutting voice both ways. If it happens mid-game, the
  blocker is told they won't hear that player, and what they write is hidden, though the blocker can choose to see it. Anyone can hide what someone writes without blocking them;
- choose push-to-talk or an open mic, unless the room requires push-to-talk;
- switch to text-only at any time;
- leave and report in two clicks.

### The Narrator and moderators can

- mute someone's microphone for the whole room, enforced by the server;
- take away someone's voice for the rest of the game;
- remove a player, or lock the room.

A Narrator's power stops at their own game, and a moderator's at their level. Every use goes in
the audit log.

### Recording and captions

- **No recording by default, and continuous recording is never offered.** Later, a space can opt
  in to a **buffer saved only on report**: the last few minutes of public voice are held in memory
  and thrown away unless someone reports. There's a notice on joining voice, it never covers
  private voice, and a saved clip lasts as long as its report. In rooms minors can join it's off,
  and only the instance operator can turn it on, never a space. The flagship keeps it off
  ([ADR 0014](../adr/0014-seats-and-retention.md)).
- **Voice reports get a log of who spoke when,** not what was said. The reporter's own app remembers the last ten
  minutes, and nothing is kept unless they report ([ADR 0108](../adr/0108-who-spoke-when.md)).
- **Captions are live only and never stored.** Each speaker's own device makes them, if they choose. A reporter can attach
  captions they saw on their own screen, and the server can tell that it sent them
  ([ADR 0169](../adr/0169-live-captions.md)). That keeps "voice isn't recorded" true.

### Minors

- **Minors can talk in a room's main voice space.**
- **Private voice between a minor and an adult is off by default.** Whispers between them fall
  back to text, which can be reported. The flagship keeps this.
- **Video for minors is off by default.** Only the instance operator can allow video in spaces
  minors can join; spaces can't. The flagship keeps video to adults-only spaces.

### New accounts and Discord

- **In public listed games, and games people are matched for, voice needs an account at least 24 hours old.** Invite games have no
  delay, because players there already know each other.
- **Discord voice (milestone 2) is Discord's,** with Discord's own safety tools and terms. Our
  text, reports and listings stay ours, and we never assume Discord tells us anyone's age.

## 7. Minors

**"Spaces for minors" means every space minors can join:** mixed 13+ and teens only. The flagship
launches with mixed 13+ public spaces, so the protections apply where minors actually are. As with
everything in this section, each protection is a default the flagship runs and other instances can
change.

Already settled elsewhere: minors have the generated and built-in pictures only, and aren't
shown photos that adults upload ([ADR 0060](../adr/0060-uploaded-photos.md)); paid
listings that can be hidden and no public in-person listings ([community.md](community.md));
messages checked by the name filter ([table.md](table.md)); game records kept 90 days, then
summarised, and spectating limited to members ([engine.md](engine.md)); viewer predictions off;
and personalised recommendations for adults only.

### Protections that go with each minor

The policy engine has a rule for each of these but table chat and location, which need none
([ADR 0049](../adr/0049-protections-for-minors.md)). Messages, friends, profiles, chat links and streaming all ask it.

- **Outside games:** adults can't send direct messages or friend requests to minors, and minors
  can't message adults. Minors can message and befriend other minors they share a space with. A
  space moderator can message a minor in that role, marked as moderation and written to the audit
  log.
- **Inside games:** table chat works as normal. Private conversations between a minor and an adult
  are text only, kept for 30 days like other chat, and can be reported.
- **Not discoverable:** minors never appear in suggestions, their profile is visible only to
  people in a space they share, their game history is private, and location is never shown.
- **Links:** in spaces minors can join, links in chat are plain text that can't be clicked, unless
  they're on the instance's allowed list, `[chat] links` in its file. Minors can't send links in direct messages.
- **Paid games:** a space minors can join can hide listings that cost money. Where it doesn't, the page to pay at is plain
  text too ([ADR 0148](../adr/0148-games-that-cost-money.md)).
- **Streaming:** a game with a minor seated can't be broadcast through the streaming tools, ahead
  of the UK's livestreaming limits for under-16s.

### Teens-only spaces

[ADR 0062](../adr/0062-teens-only-spaces.md) has the details, and why.

Before teens-only spaces can be turned on, the operator fills in a checklist, at `/console/safeguarding`:

1. a named safeguarding lead, shown on the Safety settings page;
2. at least one moderator marked as vetted, with the date, using a check like the UK's DBS or a
   local equivalent;
3. a published response time for urgent reports.

Every adult in a teens-only space has to be vetted and have a role in running it, its owner included.
Only vetted moderators see its reports. If it lists its games, only people under 18 and those who help run it are shown them
([ADR 0149](../adr/0149-teens-only-listings.md)). An instance can narrow that to its own team. An operator
can waive the checklist: the waiver is confirmed, written to the audit log and shown on the Safety
settings page. Letting in adults who aren't vetted takes the waiver, and is a safety setting of its own. The flagship keeps the checklist, and keeps teens-only spaces off until it has a
vetted team (overview decision 10).

## 8. The audit log

The audit log records what moderators and operators do, so power is accountable and decisions can
be checked when they're challenged.

### What's logged

- **Moderation:** every action, including private notes, protective holds placed and lifted,
  forced renames, and approvals to move to an older age band.
- **Looking at sensitive things:** opening a full game record, viewing someone's name history,
  exporting evidence, and reporting a case to NCMEC, the NCA or police.
- **Power and settings:** granting or removing roles, including moderator, admin and vetted
  status; every change to a safety setting, with loosenings marked; and checklist waivers.
- **Live tools:** a Narrator or moderator muting, removing voice, removing a player or locking a
  room.
- **Contact:** a moderator writing to a member as one, whatever their age.
- **Data:** legal holds placed and released, and deletion requests.

Play and chat aren't logged here. They have their own records and retention.

### Entries

- **Each entry records** who, with their role and level at the time; what was done; to whom or
  what; before and after; the reason; when; and a link to the case.
- **Entries can't be changed.** Nothing can be edited or deleted, and the database enforces it. A
  correction is a new entry.
- **Tampering shows.** Each entry carries a fingerprint of the one before it, so a removed or
  altered entry breaks the chain. The operator can export a daily fingerprint to keep elsewhere
  ([ADR 0044](../adr/0044-a-chained-audit-log.md)).
- **It's separate from the server's technical logs,** and skipped by the normal clean-ups.

### Who can read it

- **Group admins** read their group's entries, **space admins** their space's, and the
  **operator** everything. A space's has its groups' too, and people in it are called what they are in the
  space ([ADR 0058](../adr/0058-overseeing-spaces.md)).
- **The operator can grant a read-only auditor role,** for example to a safeguarding lead or a
  trustee, so someone other than the operator can check the operator.
- **Every read by the operator or an auditor is itself logged.**
- **An entry about a case its reader is part of** shows only its number and time, by the same rule that
  keeps the case from them on the desk. Entries never show a room's id, which would let someone in.
- **People can see actions taken about them,** and request their own entries under data-protection
  rights, with other people's details removed. Reporters stay hidden from anyone who can't see the
  case.

### How long it's kept

- **Two years by default,** which the instance can change, to a year or more
  (`[database] keep_audit_log_days`). Then what an entry said is deleted. Its fingerprints stay, so
  the rest of the chain can still be checked.
- **Entries tied to a legal hold or a report to the authorities** are kept until the hold is
  released, and at least a year, as US law requires for reported content.
- **When an account is deleted,** its entries stay until then, unless a hold applies. They name the
  person only by an id that leads nowhere.

## 9. How it's stored

`crates/hushfire-server/src/moderation` holds the types and queries, and migration
`0013_safety.sql` the tables. Every table carries the tenant
([ADR 0027](../adr/0027-tenancy.md)).

| Table                | Holds                                                                     | What the server may change                                               |
| -------------------- | ------------------------------------------------------------------------- | ------------------------------------------------------------------------ |
| `blocks`             | Who has blocked whom, and what they were called then (`0019`)             | Add and delete                                                           |
| `reports`            | Who reported what, the category, their words and the evidence             | Add; move its queue, status, moderator, outcome and legal hold           |
| `moderation_actions` | What was done, to whom, at which level, by whom, why and until when       | Add; end early                                                           |
| `instance_team`      | Who moderates, operates and audits the instance (`0018`)                  | Moderators and auditors, by a function, for an operator (`0024`, `0025`) |
| `report_present`     | Which accounts were in the room a report came from (`0018`)               | Add only                                                                 |
| `appeals`            | What someone said against an action, and what was decided (`0018`)        | Add; decide                                                              |
| `audit_log`          | Who did what, in which role, to whom or what, before and after, why, when | Add only                                                                 |
| `audit_log_cleared`  | What's left of old entries: number, time and fingerprints (`0016`)        | Nothing                                                                  |
| `safety_settings`    | The instance's safety settings, each time they were set (`0015`)          | Add only                                                                 |
| `held_accounts`      | A copy of the account a held case is about (`0021`)                       | Nothing                                                                  |
| `referrals`          | Whom a case was reported to outside, and the reference number (`0021`)    | Add only                                                                 |
| `report_photos`      | A copy of the photo a report is about (`0034`)                            | Add only                                                                 |
| `taken_photos`       | Fingerprints of photos taken down, so they can't come back (`0034`)       | Add and delete                                                           |
| `instance_setup`     | That the instance is set up, and when (`0022`)                            | Add only                                                                 |
| `setup_codes`        | Hashes of the codes to set it up with (`0022`)                            | Add and delete                                                           |

- **The database refuses the rest,** because the server's login isn't granted it. A bug, or someone
  who takes over the server, can't rewrite evidence or delete a record. It clears old audit entries
  by calling a database function that refuses any less than a year old, and closed cases by another
  (`0018`) that also refuses any on hold or with an appeal waiting.
- **An action and its audit entry are written by one function,** in one transaction.
- **When an account is deleted,** its blocks go. Reports and actions stay without its id, shown as a
  former account. A case on hold also keeps a copy of the account it's about. The audit log can't
  change, so it keeps the id, which then leads to nobody. That's why an entry must never hold
  anyone's name.
- **A guest is a number within a room,** so they can be named only beside that room, and nothing can
  be done to them above it.
- **An account's band rolls over** in the regular sweep, from its month and year of birth. It only
  ever moves up.

## Testing

- **Policy engine:** table-driven tests for each action, and property tests that no setting turns
  off the two fixed protections and no space or group setting loosens its instance's.
- **Age bands:** every way into a game checks the band, including invite links and taking a seat,
  and bands roll over on birthdays.
- **Reports:** a report's snapshot never holds anything outside the reporter's view, the same
  projection test as everything else ([AGENTS.md](../../AGENTS.md), invariant 1).
- **Minors:** for each protection, a test shows who can and can't make contact, across bands and
  audience ratings.
- **Audit log:** entries can't be edited or deleted, and a broken fingerprint chain is detected.
- **Accessibility:** the age screen, report flow, moderation tools and Safety settings page get
  `axe-core`, keyboard and screen-reader checks ([ADR 0005](../adr/0005-accessibility.md)).

## Next steps

1. **The age screen and guest-room audience** ✓, so online rooms can open to guests
   ([ADR 0022](../adr/0022-guest-ages-and-room-audiences.md)).
2. **The data model from day one** ✓ (section 9): age band, how age was given, country, the block
   table, reports, moderation actions and the audit log, with a tenant ID on every record.
3. **The policy engine** ✓ as typed settings with presets, and its property tests (section 3).
4. **ADRs** ✓ for two decisions of lasting weight: instances own their safety rules, with two fixed protections ([ADR 0028](../adr/0028-instances-own-safety-rules.md)); and one server-side policy engine built from typed settings ([ADR 0029](../adr/0029-one-policy-engine.md)).
5. **[The operator safety guide](../operators/README.md)** ✓ the runbook for NCMEC and the NCA, a
   risk-assessment template, and the Safety settings page.
