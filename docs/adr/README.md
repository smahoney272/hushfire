# Architecture Decision Records

An ADR records one significant decision: the context, what was decided, and what follows from it.
ADRs are how contributors learn _why_ Hushfire is the way it is.

**Start here:** [0001](0001-tech-stack.md) (tech stack), [0002](0002-licensing-and-contributions.md)
(licensing), [0003](0003-third-party-content.md) (content policy),
[0004](0004-whitelabel-instances.md) (whitelabelling), [0005](0005-accessibility.md)
(accessibility), [0006](0006-game-log.md) (event log), [0007](0007-ability-language.md) (ability
language), [0008](0008-core-modules-and-packs.md) (modules and packs), [0010](0010-three-layers.md)
(truth, appearance and knowledge), [0012](0012-game-authority.md) (authority),
[0019](0019-screen-format.md) (screen format), [0027](0027-tenancy.md) (tenancy) and
[0028](0028-instances-own-safety-rules.md) (safety rules).

**Write one when** a change picks a technology, sets a cross-cutting rule, changes a public
format such as game definitions or the wire protocol, or reverses an earlier ADR.

**Process:** copy the template below into `NNNN-short-title.md` (next free number) and open a PR
with status `Proposed`. It becomes `Accepted` when merged. ADRs are never deleted. A later ADR
marks an earlier one `Superseded by NNNN`.

| ADR                                                       | Title                                                                                         | Status   |
| --------------------------------------------------------- | --------------------------------------------------------------------------------------------- | -------- |
| [0001](0001-tech-stack.md)                                | Technology stack                                                                              | Accepted |
| [0002](0002-licensing-and-contributions.md)               | Licensing and contributions                                                                   | Accepted |
| [0003](0003-third-party-content.md)                       | Game content and third-party IP                                                               | Accepted |
| [0004](0004-whitelabel-instances.md)                      | Whitelabel instances from day one                                                             | Accepted |
| [0005](0005-accessibility.md)                             | Accessibility is a release requirement                                                        | Accepted |
| [0006](0006-game-log.md)                                  | What the game log records                                                                     | Accepted |
| [0007](0007-ability-language.md)                          | The ability language, version 1                                                               | Accepted |
| [0008](0008-core-modules-and-packs.md)                    | Core, standard library and packs                                                              | Accepted |
| [0009](0009-pack-format.md)                               | Packs are YAML compiled to canonical JSON                                                     | Accepted |
| [0010](0010-three-layers.md)                              | Truth, appearance and knowledge are separate                                                  | Accepted |
| [0011](0011-pack-versioning.md)                           | Pack versions and pinned games                                                                | Accepted |
| [0012](0012-game-authority.md)                            | Who runs the game, online and in person                                                       | Accepted |
| [0013](0013-release-points.md)                            | Information is delivered at release points                                                    | Accepted |
| [0014](0014-seats-and-retention.md)                       | The log refers to seats, and data is kept in tiers                                            | Accepted |
| [0015](0015-one-routed-connection.md)                     | One routed connection per game                                                                | Accepted |
| [0016](0016-pack-defined-channels.md)                     | Channels are defined by packs                                                                 | Accepted |
| [0017](0017-scope-chain.md)                               | Permissions follow a chain of scopes                                                          | Accepted |
| [0018](0018-pack-scripting-language.md)                   | Packs script in Rhai                                                                          | Accepted |
| [0019](0019-screen-format.md)                             | What a screen receives                                                                        | Accepted |
| [0020](0020-abilities-in-packs.md)                        | Abilities in packs                                                                            | Accepted |
| [0021](0021-online-rooms.md)                              | Online rooms, joined by link                                                                  | Accepted |
| [0022](0022-guest-ages-and-room-audiences.md)             | Guests' ages and room audiences                                                               | Accepted |
| [0023](0023-role-categories-in-packs.md)                  | Role categories and count changes in packs                                                    | Accepted |
| [0024](0024-borrowed-turns-and-first-nights.md)           | Borrowed abilities and first nights in the night order                                        | Accepted |
| [0025](0025-free-text-in-prompts.md)                      | Free text in prompts                                                                          | Accepted |
| [0026](0026-accounts-and-sign-in.md)                      | Accounts and sign-in                                                                          | Accepted |
| [0027](0027-tenancy.md)                                   | Tenancy: one brand per deployment, built for many                                             | Accepted |
| [0028](0028-instances-own-safety-rules.md)                | Instances own their safety rules, with two fixed protections                                  | Accepted |
| [0029](0029-one-policy-engine.md)                         | One server-side policy engine, built from typed settings                                      | Accepted |
| [0030](0030-module-timers.md)                             | Modules hear their own timers                                                                 | Accepted |
| [0031](0031-setups-add-to-the-plan.md)                    | Setups add phases to the plan, and list the rules they show                                   | Accepted |
| [0032](0032-the-night-runs-the-games-rules.md)            | The night runs the game's own rules                                                           | Accepted |
| [0033](0033-seats-join-leave-and-move.md)                 | Seats join, leave and move mid-game                                                           | Accepted |
| [0034](0034-drop-in-roles.md)                             | Drop-in roles                                                                                 | Accepted |
| [0035](0035-room-seats.md)                                | A room keeps who holds each seat                                                              | Accepted |
| [0036](0036-setup-phase-settings.md)                      | Setups set module settings on the pack's phases                                               | Accepted |
| [0037](0037-in-person-relay-and-backup.md)                | In-person games reach phones through a room, and back up encrypted                            | Accepted |
| [0038](0038-setups-replace-exits.md)                      | Setups replace a pack phase's exits                                                           | Accepted |
| [0039](0039-night-turns-ask-other-seats.md)               | Night turns ask other seats                                                                   | Accepted |
| [0040](0040-shown-alive-and-hidden-deaths.md)             | Shown alive, and hidden deaths                                                                | Accepted |
| [0041](0041-two-narrators-as-a-game-rule.md)              | Two Narrators as a game rule                                                                  | Accepted |
| [0042](0042-modules-hear-each-other.md)                   | Modules hear each other and the Narrator's corrections                                        | Accepted |
| [0043](0043-the-games-come-from-the-packs.md)             | The games come from the packs installed                                                       | Accepted |
| [0044](0044-a-chained-audit-log.md)                       | The audit log is chained, and old entries keep only their fingerprints                        | Accepted |
| [0045](0045-evidence-is-the-reporters-own-screen.md)      | A report's evidence is the reporter's own screen                                              | Accepted |
| [0046](0046-cases-statements-and-appeals.md)              | Cases, statements of reasons and appeals                                                      | Accepted |
| [0047](0047-blocks-between-accounts.md)                   | Blocks are between accounts, and checked on the way into a room                               | Accepted |
| [0048](0048-name-and-text-checks.md)                      | Names are checked by whole words, with our own checker                                        | Accepted |
| [0049](0049-protections-for-minors.md)                    | Protections for minors, and a hold on child-safety reports                                    | Accepted |
| [0050](0050-rate-limits.md)                               | Limits on what one connection can do                                                          | Accepted |
| [0051](0051-safety-settings-page.md)                      | A public Safety settings page made from the settings                                          | Accepted |
| [0052](0052-handing-a-case-over.md)                       | Handing a case over                                                                           | Accepted |
| [0053](0053-first-start.md)                               | First start                                                                                   | Accepted |
| [0054](0054-the-team-in-the-console.md)                   | Changing the team in the console                                                              | Accepted |
| [0055](0055-spaces-and-groups-in-the-database.md)         | Spaces and groups in the database                                                             | Accepted |
| [0056](0056-queues-for-spaces-and-groups.md)              | Queues for spaces and groups                                                                  | Accepted |
| [0057](0057-bans-and-appeals-in-spaces.md)                | Bans and appeals in spaces                                                                    | Accepted |
| [0058](0058-overseeing-spaces.md)                         | Overseeing spaces                                                                             | Accepted |
| [0059](0059-profiles.md)                                  | Profiles                                                                                      | Accepted |
| [0060](0060-uploaded-photos.md)                           | Uploaded photos                                                                               | Accepted |
| [0061](0061-custom-roles.md)                              | Custom roles                                                                                  | Accepted |
| [0062](0062-teens-only-spaces.md)                         | Teens-only spaces                                                                             | Accepted |
| [0063](0063-text-chat.md)                                 | Text chat: who can read and write                                                             | Accepted |
| [0064](0064-chat-in-rooms.md)                             | Chat in rooms                                                                                 | Accepted |
| [0065](0065-moderating-chat.md)                           | Reporting and moderating chat                                                                 | Accepted |
| [0066](0066-pausing.md)                                   | Pausing a game                                                                                | Accepted |
| [0067](0067-replacing-a-player.md)                        | Replacing a player who's gone                                                                 | Accepted |
| [0068](0068-co-narrators-and-handover.md)                 | Co-Narrators and handover                                                                     | Accepted |
| [0069](0069-timers-for-every-wait.md)                     | Timers for every wait                                                                         | Accepted |
| [0070](0070-games-without-a-narrator.md)                  | Games without a Narrator                                                                      | Accepted |
| [0071](0071-rooms-without-a-narrator.md)                  | Rooms without a Narrator                                                                      | Accepted |
| [0072](0072-information-policies.md)                      | Information policies                                                                          | Accepted |
| [0073](0073-changing-timers.md)                           | Changing timers during a game                                                                 | Accepted |
| [0074](0074-hints-for-the-narrator.md)                    | Hints for the Narrator                                                                        | Accepted |
| [0075](0075-ready-to-vote.md)                             | Ready to vote                                                                                 | Accepted |
| [0076](0076-extra-time-for-a-player.md)                   | Extra time for a player                                                                       | Accepted |
| [0077](0077-changing-tonights-order.md)                   | Changing tonight's order                                                                      | Accepted |
| [0078](0078-choosing-at-the-same-time.md)                 | Choosing at the same time                                                                     | Accepted |
| [0079](0079-the-end-of-game-reveal.md)                    | The end-of-game reveal                                                                        | Accepted |
| [0080](0080-game-modifiers.md)                            | Game modifiers                                                                                | Accepted |
| [0081](0081-player-states.md)                             | Player states                                                                                 | Accepted |
| [0082](0082-preferences-in-the-deal.md)                   | Preferences in the deal                                                                       | Accepted |
| [0083](0083-states-that-stop-abilities.md)                | States that stop abilities                                                                    | Accepted |
| [0084](0084-spreading-teams-around.md)                    | Spreading teams around                                                                        | Accepted |
| [0085](0085-changing-who-decides.md)                      | Changing who decides what players learn                                                       | Accepted |
| [0086](0086-chat-rules.md)                                | Rules for a room's chat                                                                       | Accepted |
| [0087](0087-editing-messages.md)                          | Editing messages in a room's chat                                                             | Accepted |
| [0088](0088-reactions.md)                                 | Reactions to messages in a room's chat                                                        | Accepted |
| [0089](0089-claiming-a-role.md)                           | Claiming a role in a room's chat                                                              | Accepted |
| [0090](0090-turning-channels-off.md)                      | Turning a game's channels on and off                                                          | Accepted |
| [0091](0091-side-rooms.md)                                | Side rooms                                                                                    | Accepted |
| [0092](0092-leaving-side-rooms.md)                        | Calling people back from side rooms                                                           | Accepted |
| [0093](0093-whispers.md)                                  | Whispers to a neighbour                                                                       | Accepted |
| [0094](0094-private-talks.md)                             | The Narrator's private talks with several players                                             | Accepted |
| [0095](0095-limits-on-private-talk.md)                    | A setup's limits on private talk                                                              | Accepted |
| [0096](0096-watching-a-room.md)                           | Watching a room from a link                                                                   | Accepted |
| [0097](0097-notes-stay-on-the-device.md)                  | Players' notes stay on their device                                                           | Accepted |
| [0098](0098-rooms-without-aids.md)                        | Rooms without aids                                                                            | Accepted |
| [0099](0099-storing-packs.md)                             | Packs are stored whole, by fingerprint                                                        | Accepted |
| [0100](0100-installing-packs.md)                          | Operators install packs in the console, and spaces add their own                              | Accepted |
| [0101](0101-exact-rules-text.md)                          | Exact rules text is a tree of templates that the app words                                    | Accepted |
| [0102](0102-setups-of-your-own.md)                        | A setup of your own is a pack's setup with changes                                            | Accepted |
| [0103](0103-keeping-setups.md)                            | Setups are kept on a device, with an account or in a space                                    | Accepted |
| [0104](0104-the-role-maker.md)                            | New roles are made on the server, as ordinary packs                                           | Accepted |
| [0105](0105-scripts-calculate.md)                         | A script is a calculation                                                                     | Accepted |
| [0106](0106-two-tracks-each.md)                           | Each player speaks into one of two tracks                                                     | Accepted |
| [0107](0107-controls-over-voice.md)                       | Voice is turned down on your own device, and mutes hold for everyone                          | Accepted |
| [0108](0108-who-spoke-when.md)                            | A report says who spoke when, from the reporter's own app                                     | Accepted |
| [0109](0109-pack-pictures.md)                             | Pictures from packs an operator installed                                                     | Accepted |
| [0110](0110-metrics.md)                                   | Metrics are totals, on an address of their own                                                | Accepted |
| [0111](0111-discord-voice-bot.md)                         | The Discord bot moves people between channels that everyone may see                           | Accepted |
| [0112](0112-traces.md)                                    | Traces hold only what the server chose to write                                               | Accepted |
| [0113](0113-public-listings.md)                           | Public listings are a space's invitations                                                     | Accepted |
| [0114](0114-saved-searches.md)                            | Saved searches stay private, and a calendar link is a secret                                  | Accepted |
| [0115](0115-team-missions.md)                             | Team missions are four modules                                                                | Accepted |
| [0116](0116-joining-a-listed-game.md)                     | A seat in a listed game belongs to an account                                                 | Accepted |
| [0117](0117-claims-and-challenges.md)                     | Claims and challenges are one module                                                          | Accepted |
| [0118](0118-decks-and-hands.md)                           | One module deals, collects and counts cards                                                   | Accepted |
| [0119](0119-coins.md)                                     | Coins belong to the player, and actions price themselves                                      | Accepted |
| [0120](0120-staged-dealing.md)                            | Dealing in stages is dealing cards again                                                      | Accepted |
| [0121](0121-trials.md)                                    | A trial is a module that follows a vote                                                       | Accepted |
| [0122](0122-scores-over-several-rounds.md)                | Scores over several rounds are kept inside one game                                           | Accepted |
| [0123](0123-secret-deeds-in-the-reveal.md)                | The end-of-game reveal says what players did in secret                                        | Accepted |
| [0124](0124-polls.md)                                     | A poll is a module of its own, and its pack writes the question                               | Accepted |
| [0125](0125-cues-and-unseen-cards.md)                     | The plan can cue the pack's abilities, and cards can move unseen                              | Accepted |
| [0126](0126-matchmaking.md)                               | Whoever waits for the same game is put in a room together                                     | Accepted |
| [0127](0127-reliability-record.md)                        | A record of whether people come to games they have a seat in                                  | Accepted |
| [0128](0128-kudos.md)                                     | Thanking people after a game                                                                  | Accepted |
| [0129](0129-new-accounts-and-trusted-narrators.md)        | Smaller limits for people new to listed games, and Narrators a space trusts                   | Accepted |
| [0130](0130-a-spaces-cut-off.md)                          | Each space says when it's late to give up a seat                                              | Accepted |
| [0131](0131-news.md)                                      | News is only what's still true                                                                | Accepted |
| [0132](0132-news-by-email.md)                             | News by email is chosen, and says only what's still true                                      | Accepted |
| [0133](0133-follows.md)                                   | Someone is followed in one space, and never told                                              | Accepted |
| [0134](0134-friends.md)                                   | Friends know each other by the name where they met                                            | Accepted |
| [0135](0135-direct-messages.md)                           | Direct messages are for people who know each other, and wait during a game                    | Accepted |
| [0136](0136-who-sees-what.md)                             | Each person chooses who can reach them, and never says so to whoever they keep out            | Accepted |
| [0137](0137-pages-for-hosts.md)                           | Whoever runs a listed game has a page in that space, reached from the game                    | Accepted |
| [0138](0138-games-that-repeat.md)                         | A game that repeats lists one session at a time, by its host's clock                          | Accepted |
| [0139](0139-standing-rosters.md)                          | Regulars are kept a seat in each session, and take it each time                               | Accepted |
| [0140](0140-listing-templates.md)                         | A template is a listing without its start, kept for oneself or shared in a space              | Accepted |
| [0141](0141-writing-as-moderators.md)                     | A space's moderators write to a member as one, and read it together                           | Accepted |
| [0142](0142-publishing-setups.md)                         | A setup is published as its name and its choices, and nobody is told whose it is              | Accepted |
| [0143](0143-likes-and-plays.md)                           | A setup is liked by accounts that have played it, and counted by what's played                | Accepted |
| [0144](0144-publishing-templates.md)                      | A listing's template is published without its area or whose it is                             | Accepted |
| [0145](0145-leagues.md)                                   | A league keeps score for those who join it, once a game is revealed                           | Accepted |
| [0146](0146-trusted-pack-publishers.md)                   | An operator can trust someone's packs, so they don't wait                                     | Accepted |
| [0147](0147-the-rule-builder.md)                          | The rule builder makes rules from a short, fixed list of parts                                | Accepted |
| [0148](0148-games-that-cost-money.md)                     | A listed game can say what it costs, and is paid for somewhere else                           | Accepted |
| [0149](0149-teens-only-listings.md)                       | Teens-only spaces can list their games, and no other adult is told                            | Accepted |
| [0150](0150-public-feed-of-listings.md)                   | A public feed of listed games, for the spaces that choose it                                  | Accepted |
| [0151](0151-your-games-and-what-others-see.md)            | Your games are yours: a private dashboard, and a small profile for others                     | Accepted |
| [0152](0152-recaps.md)                                    | Recaps: looking back on a game that's over                                                    | Accepted |
| [0153](0153-replays.md)                                   | Replays: stepping through a game that's over                                                  | Accepted |
| [0154](0154-space-stats.md)                               | A space's stats, and keeping a copy of a recap                                                | Accepted |
| [0155](0155-narrator-insights.md)                         | What a Narrator sees of the games they've run                                                 | Accepted |
| [0156](0156-sharing-a-recap.md)                           | A Narrator's note on a game, and sharing a recap by its link                                  | Accepted |
| [0157](0157-cameras.md)                                   | Cameras in a room's voice                                                                     | Accepted |
| [0158](0158-commands-on-discord.md)                       | Commands typed on Discord                                                                     | Accepted |
| [0159](0159-listings-on-discord.md)                       | Listed games posted to a channel on Discord                                                   | Accepted |
| [0160](0160-news-by-discord-message.md)                   | News by Discord message                                                                       | Accepted |
| [0161](0161-blurring-a-camera.md)                         | Blurring what's behind someone                                                                | Accepted |
| [0162](0162-signing-on-camera.md)                         | Signing on camera                                                                             | Accepted |
| [0163](0163-covering-whats-private-on-a-stream.md)        | Covering what's private on a stream                                                           | Accepted |
| [0164](0164-cameras-in-side-rooms.md)                     | Cameras in side rooms                                                                         | Accepted |
| [0165](0165-overlays-for-streams.md)                      | Overlays for streams                                                                          | Accepted |
| [0166](0166-seeing-more-than-the-table.md)                | Seeing more than the table while watching                                                     | Accepted |
| [0167](0167-more-for-a-show.md)                           | Chapters, news and pointing things out on a stream                                            | Accepted |
| [0168](0168-moving-a-game.md)                             | Moving a game between devices                                                                 | Accepted |
| [0169](0169-live-captions.md)                             | Live captions made on each speaker's own device                                               | Accepted |
| [0170](0170-rooms-on-several-servers.md)                  | Rooms on several servers, each with the lease of its own                                      | Accepted |
| [0171](0171-encrypted-backups.md)                         | Encrypted backups, a day apart, that expire                                                   | Accepted |
| [0172](0172-serving-the-app.md)                           | The server sends the app, one build for every instance                                        | Accepted |
| [0173](0173-releases-and-update-checks.md)                | Releases, and how an instance hears of them                                                   | Accepted |
| [0174](0174-correcting-an-age.md)                         | Correcting an age                                                                             | Accepted |
| [0175](0175-stricter-settings-by-country.md)              | Stricter settings by country                                                                  | Accepted |
| [0176](0176-statement-words-and-transparency-counts.md)   | Statement words and transparency counts                                                       | Accepted |
| [0177](0177-choosing-how-long-things-are-kept.md)         | Choosing how long things are kept                                                             | Accepted |
| [0178](0178-going-back-to-an-earlier-step.md)             | Going back to an earlier step                                                                 | Accepted |
| [0179](0179-when-a-game-without-a-narrator-goes-wrong.md) | When a game without a Narrator goes wrong                                                     | Accepted |
| [0180](0180-before-a-listed-game.md)                      | Before a listed game                                                                          | Accepted |
| [0181](0181-looking-after-a-space.md)                     | Moderators' private notes on members, and people learning to run games                        | Accepted |
| [0182](0182-warnings-before-time-runs-out.md)             | Sound, buzzing, long timers in someone's own time, and calendar reminders                     | Accepted |
| [0183](0183-at-the-online-table.md)                       | A way back, one player moved, seats shuffled or chosen, and setups choosing where cameras are | Accepted |
| [0184](0184-two-people-as-the-two-narrators.md)           | Two people as the two Narrators                                                               | Accepted |
| [0185](0185-preparing-the-night.md)                       | Answers prepared before anyone wakes, and how the night's deaths are told                     | Accepted |
| [0186](0186-wills-and-deafening.md)                       | Wills, notes and deafening                                                                    | Accepted |
| [0187](0187-roles-from-discord.md)                        | Roles in a space that follow a Discord server's                                               | Accepted |

## Template

```markdown
# NNNN. Title

- Status: Proposed | Accepted | Superseded by NNNN
- Date: YYYY-MM-DD

## Context

What forces are at play, and what problem needs a decision?

## Decision

What we decided, stated plainly.

## Consequences

What becomes easier or harder, and what follow-up work it creates.

## Alternatives considered

What else was on the table, and why it wasn't chosen.
```
