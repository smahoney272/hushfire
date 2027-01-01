# Community

This section describes everything around the game itself:

- accounts and profiles;
- spaces, groups and the roles people hold in them;
- the directory and listings;
- joining a game, from request to lobby;
- trust and reputation;
- history and stats;
- friends, follows, notifications and messages;
- tools for people who run games.

It's written for contributors. Read it with the [design overview](README.md#decisions-so-far),
which settles tenancy (decision 4), who can publish packs (6), accounts (7), name safety (8),
money (9) and moderation (10). Safety rules that apply across the platform (age bands, reports,
moderation queues, audit) are in `safety.md`; this section says where they apply.

## At a glance

- Permissions, settings and moderation follow a **chain of scopes**: instance, then space, then
  group. Every game lives in one, and every account has a personal space.
- **Role names are configurable.** The person running a game is the **Narrator** by default;
  packs, instances and spaces can rename it and any other role.
- **The directory** shows everything a player needs to choose a game, including accessibility
  features, and ranks by fit, never by payment.
- **Joining** handles requests, waitlists, optional standby seats, reminders and check-ins that
  flag rather than punish, and a lobby before the start.
- **Trust is built on facts, not ratings:** a private reliability record and positive-only kudos.
  This is a first pass, expected to change as real communities use it.
- **Stats are generous to the player and sparing to everyone else,** so they can't become
  gatekeeping.
- **Social features never leak hidden game state,** and direct messages between strangers are off
  by default.
- **Narrators get** profiles, recurring games with standing rosters, reusable templates and
  insights. Leaderboards exist only inside opt-in leagues.

## 1. Accounts and profiles

Accounts, guests and sign-in are settled in overview decision 7. [ADR 0059](../adr/0059-profiles.md) has how
profiles work. A profile has three parts:

- **Display name.** Checked by the name-safety rules (overview decision 8). A player can use a
  different display name in each space.
- **Profile picture.** Optional, with one made from the name as the default, and a built-in set to choose from.
  Accounts that are 18 or over can upload their own, on every instance whose operator hasn't turned that off
  (the owner's decision, 2026-12-24; [ADR 0060](../adr/0060-uploaded-photos.md)). Uploads
  are resized and stripped of metadata (location, camera details), and can be reported and
  removed by moderators. Minors have the built-in set only, and aren't shown uploads. A picture is
  always beside the display name, so it's decoration for a screen reader.
- **Pronouns.** Optional, chosen from a translated list (they/them, she/her, he/him, any, and
  combinations) or written in a short free-text field that goes through the same checks as names.
  They're shown next to the name at the table and read out by screen readers. The player chooses
  who sees them: everyone, their spaces only, or nobody.

Guests get a display name and a generated picture only; pronouns and uploads need an account.

**Seats freeze the profile.** When a player sits down, their seat takes a copy of their name,
picture and pronouns, and the name is locked until the game ends. A rename or picture change
mid-game can never tell anyone anything.

## 2. Spaces, groups and roles

A **space** is a community on an instance: a club, a Discord server's home, a streamer's
audience. A **group** is a smaller circle inside a space: a weekly crew, a league, a teaching
group. Both are built in milestone 2.

**The scope chain.** Permissions, settings and moderation work through a chain of scopes:
instance, then space, then group. Every check asks what each scope in the chain says.

- **Every game lives in a space or a group.** Every account has a personal space, which holds
  private invite games. A guest has no account, so their rooms go by the instance's rules. A room in a space
  or a group is for its members only, and they find it on the place's page.
- **Settings inherit down the chain,** and a lower scope can override only what the scope above
  allows: audience, enabled packs, default table settings, house rules.
- **Moderation actions state their scope.** A group ban removes someone from the group; a space
  ban from the space. Instance-wide action belongs to the operator (overview decision 10).

**Roles are granted at a scope:** owner, admin, moderator, Narrator and member, plus custom roles
built from the same permissions (such as a "Trainee Narrator" who runs games only beside someone who may run them, [ADR 0181](../adr/0181-looking-after-a-space.md)). A group moderator moderates that group; a space moderator moderates the whole space.
[ADR 0055](../adr/0055-spaces-and-groups-in-the-database.md) has what each role allows, and how far the
instance's own team reaches. [ADR 0061](../adr/0061-custom-roles.md) has who makes a custom role, and who can have one.

**Names are configurable.** A space can rename any role, built-in or custom, for its own pages and its groups'. The person
running a game is the **Narrator** by default; a pack can use its own word (for example
"Moderator" in a Mafia pack), and an instance can set its own default as part of its copy. Our
docs, code and UI use generic terms rather than any one game's vocabulary: "Narrator", "the
board", "the role list". Engine code says "facilitator".

**Joining a space or group.** Each is open, by request (with optional questions) or invite-only,
and public (in the directory), unlisted (link only) or private (members only). Today a space takes a link,
and a group is open to its space or takes one of its own ([ADR 0055](../adr/0055-spaces-and-groups-in-the-database.md)).

**Discord.** A space can be linked to a Discord server. The bot posts its listings there
([table.md section 4](table.md#4-discord)), and roles for running games can follow those people have there, for each
member who chooses it ([ADR 0187](../adr/0187-roles-from-discord.md)).

## 3. The directory

The directory is where players find games, across every space that lists publicly. Listings and
join requests arrive in milestone 3.

**A listing shows:**

- the game system and setup, linking to its roles;
- the audience rating and tags ("beginner-friendly", "league", "teaching game");
- start time in the viewer's time zone, length, and whether it repeats;
- how it's played: online (voice, text-only, Discord, video allowed) or in person;
- the Narrator, or "automated" with the host's name; the space or group; language and experience
  level;
- seats taken, open and waitlisted, in text as well as visuals;
- accessibility features ("text-only friendly", "captions on", "no video", "extra time
  allowed");
- whether it's paid, with the external link (overview decision 9; spaces for minors can hide paid
  listings);
- where it's streamed, if it is, with a "live now" badge ([ADR 0180](../adr/0180-before-a-listed-game.md)).

**In-person listings show only an approximate area.** The exact address goes only to accepted
players. Spaces for minors have no public in-person listings. That's every space someone under 18 can join
([safety.md section 7](safety.md#7-minors)), so a game in person is listed only in an adults-only space, and if the space stops being one, the listing is shown to
nobody. An area can't have a number in it, which leaves out most addresses and postcodes.

**Finding games.** Filters for every field, saved filter sets, full-text search, a calendar view
with export or subscription, and saved searches with alerts.

**Ordering.** Listings are ranked by fit (filters, start time, open seats, language, time zone),
with a "why am I seeing this" line. Ranking uses only the listing and the viewer's current
filters. Personalised recommendations from play history are opt-in, and for adults only. They aren't built, and may come after version 1.

A filter leaves out every game that doesn't match it. What's left is ordered by five things, in this order of weight:

1. It has a free seat.
2. It's in the language they're using the app in.
3. It starts within a day, or failing that within a week.
4. It starts between 8 in the morning and 11 at night where they are.
5. Of two that fit as well, the one that starts sooner.

Each listing says which it has, and anyone can put what starts soonest first instead.

On a calendar, a game is on the day it starts where they are. The file for a calendar app is made on their device, and has the listing's page in it. It
doesn't follow a game that's moved. A saved search's calendar link does (`COM2f`).

Someone can save a search with a name, and is then told how many games are new in it when they come back. Each can have a secret link that a calendar app
subscribes to ([ADR 0114](../adr/0114-saved-searches.md)). New games can be in their news too, in the app, by email or by Discord message (`COM6c`).

Unless they save it, what someone looks for isn't kept, and isn't in the page's address or the request's: a filter such as "screen reader users welcome" can say
something about them. Search looks only at what a listing shows, so a group outsiders don't know of isn't found by its name. It doesn't look at who runs
a game, because the directory is for finding games and not people.

**Quick play (milestone 3).** "Play now" shows games that start within 15 minutes and have a free
seat, and looks for new ones every minute. Someone can also wait there for enough people to play a
game the rules run, and is put in a room with them ([ADR 0126](../adr/0126-matchmaking.md)).

**Keeping it clean.** Listings can be reported and unlisted. New accounts have limits on public
listings (section 5). Spaces and groups can feature up to three of their own games on their own page ([ADR 0180](../adr/0180-before-a-listed-game.md)), but nobody can pay for
placement in the instance directory.

## 4. Joining a game

**How a listing takes players:**

- **Instant:** take an open seat.
- **Request:** the Narrator approves, with optional questions ("Played before?").
- **Invite-only:** a private link or named players.

Auto-accept rules mix these, for example "members of this space join instantly, everyone else
requests". A request can carry a **private note to the Narrator**: that the player is new ("teach
me as we go"), or what they need ("I'll be text-only", "I need extra time").

What's built so far is taking a seat, asking for one (`COM3a`) or waiting for one (`COM3c`), letting in the space's own people at once and asking everyone questions (`COM3d`), inviting people (`COM3g`), and the game's room and a game in person's address (`COM3b`). Standing by and saying whether you're still coming are too. [ADR 0116](../adr/0116-joining-a-listed-game.md) says who can have a seat and who's told of it.

**Waitlists.** When seats are full, players join an ordered waitlist. A freed seat is offered to
the next person with a time limit to accept, which shrinks as the game gets closer: hours when
it's days away, minutes when it's about to start. If they don't accept, the offer moves on. It's
kept for a quarter of the time until the game starts, from 10 minutes to a day.

**Standby players** (optional, turned on by the Narrator). Up to five of those on the waitlist can
stand by: they come to the lobby at the start, and the Narrator gives them a no-show's seat there,
or a gone player's later. The listing says how many there are, and whether people can come late.

**Before the game:**

- **Reminders** by email, app notification or Discord message, as each player chooses. The calendar file has one too.
- **Check-ins** ("Still coming?") in the last day before the start. Players who don't answer are
  flagged to the Narrator, not removed, because releasing seats automatically punishes people
  who just missed a notification. A Narrator can turn on auto-release for their own games, which
  lets those seats go 2 hours before the start.
- **The lobby** opens 15 minutes before the start. Players take their seats, try voice, and read the setup's role list. They can test their microphone alone and read a short primer. The Narrator swaps in standby
  players. The Narrator decides whether late arrivals can still join before the first night.

**Leaving.** One tap, any time, and the waitlist moves up. Late cancellations and no-shows are
recorded for the reliability record (section 5).

**Safety on joining.** Age bands are checked on request and on join, so nobody can join a game
outside the room's audience rating ([safety.md section 2](safety.md#2-ages-and-audiences)). A
Narrator can't approve someone who has blocked them, or whom they've blocked. Join answers and
private notes follow the retention rules for free text.

## 5. Trust and reputation

Social deduction is a game about lying, so public ratings go badly: losers rate liars low, and
pile-ons follow. Trust here is built on facts, shown only to the people who need them.

This is a **first pass**. It is expected to change over several iterations once real communities
use it.

**Reliability record.** Late cancellations and no-shows over a rolling six months, plus
experience as a band (new, some, experienced) rather than a count of games. Narrators and space
moderators see it when someone requests a seat; it's private unless the player chooses to show
it on their profile. Cancelling before the space's cut-off (24 hours by default) never counts,
and a Narrator can excuse a no-show.

It's built for listed games ([ADR 0127](../adr/0127-reliability-record.md)), with a cut-off that each space sets ([ADR 0130](../adr/0130-a-spaces-cut-off.md)), and whoever runs a game sees it. Someone can show it on their profile page too. Still to come is space moderators seeing it.

**Kudos.** After a game, players can give optional, positive-only tags ("welcoming", "great
Narrator", "good teacher"), shown as counts ("Welcoming ×12"). There are no negative tags and no
star ratings. Bad behaviour goes to reports (`safety.md`). It's built for games online
([ADR 0128](../adr/0128-kudos.md)): the count is of people, nobody's told who, and others see it rounded on the games someone lists.

**Within a space.** Moderators can keep private notes on members, which only they read and which go after a year ([ADR 0181](../adr/0181-looking-after-a-space.md)), and bans apply to that space
only. Bans are not shared between spaces automatically, which would reach too far and invite
abuse. Serious cases go to instance moderation.

**New accounts** start with limits: for example, a cap on join requests per day, and no public
listings until they've played a few games. Until there are listings and requests, how many accounts
one connection can make in a day is limited ([ADR 0050](../adr/0050-rate-limits.md)). Spaces can mark the
Narrators they trust. Both are built ([ADR 0129](../adr/0129-new-accounts-and-trusted-narrators.md)): someone new can list a couple of games and have a few seats, so that a
new instance can start, and "Trusted Narrator" is a role a space gives.

## 6. History and stats

The engine keeps every game's event log ([engine.md](engine.md)), so history mostly comes free.
What matters is who sees what. Most of this lands in milestone 4.

**Recaps.** Every finished game gets a recap page: the full reveal of who was what, night by
night; a timeline of votes and deaths; the Narrator's optional notes; and a replay that steps
through the game from any player's point of view. The game's players can see it, and so can
whoever the space allows (public, members, or players only). Private chats and whispers stay
private in recaps. They're built for players and a space's members ([ADR 0152](../adr/0152-recaps.md)), with the
replay ([ADR 0153](../adr/0153-replays.md)), the Narrator's note and a link that anyone can open ([ADR 0156](../adr/0156-sharing-a-recap.md)). Retention follows the engine section; after the retention period a player can
remove their name from old games, which leaves just the seat.

**The player's own stats** ([ADR 0151](../adr/0151-your-games-and-what-others-see.md)). A full, private dashboard, clean and stat-focused: games, time
played, roles, teams, systems and setups, win rates by team and role, trends over time, and the
people they play with most.

**What others see is deliberately small,** so stats can't become gatekeeping ("must have 200
hours played"). By default a profile shows the game systems a player has played (without counts),
their kudos counts, and an optional self-described experience level. Counts, hours and win rates
are never shown to others, even if the player would like them shown, and join rules and
auto-accept can't filter on them. There are no leaderboards outside opt-in leagues (section 8).

**Narrator stats** ([ADR 0155](../adr/0155-narrator-insights.md)), private to the Narrator: games run, systems and setups, group sizes, repeat
players and kudos, plus how often each team wins per setup, to help tune balance.

**Space stats** ([ADR 0154](../adr/0154-space-stats.md)), for moderators: games per week, active and new members, no-show rate, and
popular systems and setups.

**Export.** Players can download their own history as JSON, which also meets their right to data
portability under GDPR. Narrators can export the recaps of games they ran.

## 7. Social

**Connections.** Friends are mutual. Follows are one-way, for Narrators and spaces, so a player
hears about new games without needing a friendship. Someone is followed in one space, and never
told ([ADR 0133](../adr/0133-follows.md)). A **played-with** list of recent tablemates
makes it easy to friend someone after a good game. Friends know each other by the name where they
met, and a no is silent ([ADR 0134](../adr/0134-friends.md)).

**Groups** (section 2) are found and joined by invite link, by request, or through the space's
directory, as each group chooses.

**Notifications** are chosen per type (new games from people you follow, join results,
reminders, friend requests, direct messages) and per channel (app, email, Discord message), with quiet hours and a
daily digest. The app has them for the games someone runs or is in, under News ([ADR 0131](../adr/0131-news.md)), and by email or Discord message if they choose it ([ADR 0132](../adr/0132-news-by-email.md), [ADR 0160](../adr/0160-news-by-discord-message.md)).

**Nothing social reveals hidden game state.** While seated, a player's status is only "In a
game", never which room they're in or what they're doing.

**Direct messages** are off between strangers by default: only friends and members of a shared
space can message each other. Players and spaces can loosen or tighten this. There's a
conversation for each place two people met, and nobody can write while they're in an online game
that isn't over ([ADR 0135](../adr/0135-direct-messages.md)). Open messaging is the
main route for harassment, including "you lied to me last game" messages. Minors and adults can't
message each other outside games ([safety.md section 7](safety.md#7-minors)).
A space's moderators write to a member together, as its moderators ([ADR 0141](../adr/0141-writing-as-moderators.md)).

**Privacy.** Each player chooses who sees their friends list, their status and their game
history: everyone, their spaces, friends, or nobody. They also choose who can write to them and ask
to be friends. Friends lists show only friends in common, and "In a game" is the only status
([ADR 0136](../adr/0136-who-sees-what.md)). They choose who sees the games they've played too.

## 8. Creator tools

These are for people who run games regularly. They shape whether good Narrators stay.

**Narrator profile.** A bio, the systems and setups they run, upcoming games, kudos counts, and
optional links (streams, donation pages that link out). Following a Narrator brings notices of
their new listings. Each space someone runs games in has its own, reached from their listed games
([ADR 0137](../adr/0137-pages-for-hosts.md)).

**Recurring games.** Weekly or custom schedules ("every second Friday, 8pm"), with each session
listed automatically. One session can be cancelled or moved without breaking the series. For now
it's every one to four weeks, and one session is listed at a time
([ADR 0138](../adr/0138-games-that-repeat.md)). A
**standing roster** (optional, turned on by the Narrator) keeps regulars' seats from week to
week: each regular confirms each session, and unconfirmed seats go to the waitlist at a set time,
two days before ([ADR 0139](../adr/0139-standing-rosters.md)).

**Templates.** A whole game setup saved for reuse: listing text, role list, settings, rooms, video
and channel choices, and joining rules. Templates can be shared within a space, or published
alongside packs under the same publishing rules (overview decision 6). For now one keeps what a listing
says, and a published one leaves out the area and whose it is ([ADR 0140](../adr/0140-listing-templates.md), [ADR 0144](../adr/0144-publishing-templates.md)).

**Setup directory.** Anyone setting up a game can start from a published setup instead of
building their own: the role list, its counts and its settings.

- **What's listed:** setups that ship with a pack, and setups people have published for everyone,
  under the same publishing rules as templates.
- **Finding one:** search, filters by game system, player count and age rating, and sorting
  by name, newest, likes, how often it's played and complexity.
- **Complexity** comes from the pack's ratings of each role, so it's the same for everyone, and
  is shown in words as well as a number.
- **Saving:** a Narrator can copy any setup, change it, and keep it private, share it in a space,
  or publish it. Nobody is told who published one ([ADR 0142](../adr/0142-publishing-setups.md)).
- **Likes** come from accounts that have played or run the setup, and are counted once each
  ([ADR 0143](../adr/0143-likes-and-plays.md)).

**Insights.** The Narrator stats from section 6, plus views per template: how full games get, the
no-show rate, and how often each team wins.

**Leagues and tournaments** (opt-in, per space). A space can run a season or a bracket, and
leaderboards exist only inside it, so everyone who joins knows it's competitive. A league gives a
point for playing and two more for winning, with standings for each season
([ADR 0145](../adr/0145-leagues.md)). Other scoring rules and brackets are in the later pipeline.

**Running games with others.** Co-Narrators and handover are designed in
[engine.md section 7](engine.md#7-disconnects-pauses-and-handover). Spaces can grant trusted-Narrator status, which can unlock things like
public listings or larger games.

## Testing

- **Scopes:** generated permission checks across instance, space and group, including overrides
  a lower scope may and may not make, and the scope of every moderation action.
- **No leaks through social features:** for generated games, nothing a seated player's friends,
  followers or space can see (status, notifications, recaps, stats) reveals hidden state, during
  or after the game, beyond what the recap's visibility allows.
- **Stats visibility:** what each viewer sees of a profile, reliability record and stats matches
  the rules in sections 5 and 6, whatever the player's settings.
- **Joining:** waitlist offers, expiry, standby swaps and check-ins under concurrent requests,
  with no seat given twice.
- **Safety on joining:** age bands and blocks are enforced on every path into a game (request,
  invite, waitlist, standby, auto-accept, recurring roster).
- **Accessibility:** `axe-core`, keyboard and screen-reader checks on the directory, listing,
  lobby, profile and stats pages.

## Next steps

1. Data model for scopes, roles and settings inheritance, with the permission tests, alongside
   the milestone 2 accounts work.
2. Prototype the directory and listing page in the Hearthlight direction, including the
   accessibility tags and the text versions of seat counts.
3. Design the private stats dashboard and the small public profile together, so the boundary
   between them is visible in the mockups.
4. Revisit trust and reputation once real communities have used the first pass.
5. The ADR for the scope chain is done: [ADR 0017](../adr/0017-scope-chain.md).
