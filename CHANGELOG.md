# Changelog

Notable changes to Hushfire are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions will follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html) once there is a release. Until then,
everything is under Unreleased.

Add a line under Unreleased in the same pull request as any change a player, pack author or
instance operator would notice. Internal refactors and tests don't need one.

## [Unreleased]

## [0.1.0-rc.3] - 2027-01-02

### Changed

- **Opening and joining online rooms:** signed-in accounts now skip the age screen (using their stored age band), see a compact summary row with a toggle to change their name or pronouns for the room, and find active rooms above the form. Rule changes, custom setups, saved setups, team spreading and player aids now sit inside **Game and table options**.

## [0.1.0-rc.2] - 2027-01-02

### Fixed

- Room connections wait one heartbeat interval before sending the first ping, so a client that leaves or is removed right after connecting still receives its closing reason.
- Pin `sigstore/cosign-installer` to `v4.1.4` in the release workflow and allow `deploy/try.sh` to use unprivileged proxy ports.

## [0.1.0-rc.1] - 2027-01-01

### Added

- **Roles from Discord:** a space's owner can have its roles for running games follow those on a Discord server they manage, for each member who chooses it. It only takes back what it gave, and can't give a role that reads reports or manages people.
- **Wills and notes:** in online games whose rules have them, players can write a will, which is read out once they're dead, and some can leave a note on whoever they kill. Abilities can lose or forge a will. A pack can also **deafen** a player, who then gets nothing the others say. **Pack makers** turn these on in the pack's rules.
- **Preparing the night:** **Narrators** can answer what they already know a night will ask them before anyone wakes, and are asked again if things change. They can also look over who died before everyone is told at dawn, or tell everyone themselves. **Packs** and **setups** say how a game starts, with `planning` and `deaths`.
- **Two people as the two Narrators:** in an online game where players choose which of two **Narrators** to ask, whoever leads and whoever helps are one each. Players see their names, and each Narrator sees which questions are theirs.
- **At the online table:** Alt and Q takes you back from a side room, a **Narrator** can send one player back or have one asked in, seats can be shuffled or chosen by players, and **setups** can say where cameras are off or pause them all for a private talk.
- **Warnings before time runs out:** in online games, a device beeps and buzzes with a minute and with ten seconds left, unless its settings say not to. A long timer shows the day and time it ends where you are, and **players** can save a reminder for their calendar.
- **For those who look after a space:** its **moderators** can keep private notes about members, which only they read and which are deleted after a year. A role a space makes can let people **learn to run games**: they open rooms and set games up, and start one once someone who may run games is running it with them.
- **Before a listed game:** a listing can say where it's streamed and shows **Live now**, links to its roles, and gives a calendar file with a reminder. A space can feature three of its games. The lobby has a **microphone test** and a short **how to play**.
- **When a game without a Narrator goes wrong:** a gone player's seat is offered to everyone waiting after two minutes, or as long as the setup says. A space's **moderators** who aren't playing can take a game back to when a day or night began, or mark a player dead or alive, and everyone is told why.
- **How long things are kept:** **operators** can choose how many days what people write is kept, and how games that anyone under 18 could be in went, with `keep_chat_days` and `keep_minors_games_days` under `[rooms]`. A space can keep both for less, on its page.
- **Going back further:** **Narrators** can go back to any earlier step, do it again, and put back what came after it. The board lists what players were told that no longer stands. A correction can have a reason that only Narrators read, and once the game is over the reveal lists what was put right.
- **For moderation:** **operators** can change the words moderators start a statement of reasons from, and see counts of what was reported and decided each month for a transparency report, which they can download as a spreadsheet.
- **Stricter settings by country:** **operators** can choose countries whose people get stricter safety settings, in the console. An account's country is guessed when it's made, if the instance has a place database, and its owner can correct it. The public safety page lists them.
- **Correcting your age:** the account page lets people put right the month and year of birth they gave. A younger age counts at once, and an older one waits for a **moderator**, on the moderation page.
- **Talk on Discord:** a group that meets on Discord can keep talking there. A bot makes channels for the game on a Discord server that whoever leads the room
  manages, and moves everyone who wants it at night and at dawn. Side rooms are channels there too. The channels can be kept to those who play. **Operators** turn it on with `[discord] bot = true` and `DISCORD_BOT_TOKEN`.
- **Backups:** **operators** can turn on an encrypted backup every day, which expires after 35 days, and there's a guide to restoring one.
- **Running an instance from one container:** the server sends the app too, with your name, colours, words and icons in it, so there's nothing to build for each instance. The Compose file can put HTTPS in front of it, and there's a guide to putting it on the internet. **Operators** whose theme is too hard to read now hear it from the server, which won't start.
- **Hiding what someone writes:** in a room's chat, anyone can hide someone's messages from themself, and blocking someone does it too.
- **Reporting a space or a group:** **members** can report one from its page, for its name or anything wrong with the whole of it. A space's report goes to whoever runs the instance.
- **Sending someone out during a game:** **Narrators** can take a player or someone waiting out of an online room while a game is on, and give their seat to someone else. That, and stopping someone writing, is now in the audit log.
- **Hearing of a new version:** **operators** see in the console when a newer version is out, and whether it fixes a security problem. The project's site is asked only when they look, and is told nothing about the instance. `check = false` under `[updates]` turns it off.
- **More than one server:** **operators** can run an instance on several, with a `[nodes]` section and a key. People at one table can reach any of them, and rooms move on when a server stops, so updates needn't stop games.
- **Live captions:** people in voice can have what they say captioned by their own browser, where it can do that without sending their voice anywhere. Only those who hear them are sent the captions, and nobody's told who reads them.
- **Moving an in-person game:** whoever runs one can move it to another device, by a link while there's a connection or by a file without one. The device it leaves stops running it. An answer someone gives on their phone while that device is away goes when it's back.
- **Updating by itself:** an app that's too old for its room gets the new version and comes back to the table, with what you'd written in chat and not sent.
- **Commands on Discord:** people type `/play` for the way to open a room, and `/games` for the next games in the public feed. **Operators** turn them on with `[discord] commands = true`.
- **Listed games on Discord:** a space can have its listed games posted to a channel on a Discord server, where each post is kept up to date and names nobody.
- **News by Discord message:** people can have the bot message them their news in place of email, on an instance that has one.
- **Streaming:** a setting covers your role, private chat, messages, account and invite links until you ask to see them, for when other people can see your screen. Someone who watches a room can put its seats, votes, timer and phase over their stream. In a space, they can ask to follow a player, or be shown everything by whoever runs the game, on a delay or live. An overlay can show what has just happened and what whoever talks over it points out, and a recap lists the chapters of a video.
- **Cameras:** in a room for adults only, whoever leads it can let people turn on their cameras in voice. Each person chooses, all cameras sleep at night,
  and you can make one larger or hide it for yourself. They show in people's seats too, and you can blur what's behind you. People in a side room can see each other, if whoever leads the room lets them. A Narrator can let someone sign on camera where the others have none, and anyone can join voice without a microphone. **Operators** choose where video is allowed in the safety settings.
- **Sharing a game:** where a space allows it, whoever was in a game can make a link that shows anyone how it went,
  naming nobody.
- **Notes on a game:** whoever ran a game can write a note about it, for people looking back on it.
- **Games you've run:** a page only you see, with how each setup came out, how many played and who came back. It also says how full the games listed from each
  template got, and how many people came.
- **Stats for a space:** its moderators see how many games it has each week, what's played most, and how many people come, with nobody named. Narrators can
  save a copy of how a game they ran went.
- **Replays:** step through a game that's over, seeing it as the table did, as any one player did, or as it really was.
- **Looking back:** see how a game you were in went, once it's over: who was who, and what happened from the start. A space can let all its members look back
  on its games, and its lobbies say so before you play.
- **Profiles:** your friends, people in your spaces and those you've played with lately can open a page about you. It names games you've played and what you
  were thanked for, and never says how many or how you did. You choose what's on it.
- **Your games:** a page only you can see, with the online games you've played or run, how each side did and who you play with. You can take yourself out of
  a game, or stop us keeping them.
- **Find a game:** **operators** can offer a public feed of listed games at `/api/feed`, with `[rooms] feed = true`. Each space chooses whether its games are in it, and it names nobody.
- **Find a game:** a space for teenagers only can list its games. Only under-18s and the vetted adults who help run it are shown them.
- **Find a game:** a listed game can say what it costs and where to pay, on a page of its host's own. You can look for only free ones. **Operators** and
  owners can turn these off where under-18s can join, in the safety settings.
- **Making roles:** give a role a rule of your own, put together from lists: when something happens, if something is so, then something else happens.
- **Operators:** trust someone's game packs, under Game packs in the console, so theirs don't wait for you. They're still checked, and you can stop or
  remove one at any time.
- **Pack authors:** a `cues` module gives a game's own abilities a moment to act, such as drawing a secret word, and an ability can move cards
  without their owners knowing. The [guide](docs/pack-authors/cues.md) has examples.
- **Pack authors:** test games for more families, to learn from: `gaslight-row`, `borrowed-coats`, `parted-decks`, `wrong-postcard`, `locked-box`,
  `silent-supper` and `moonlit-ball` in `content/conformance`.
- **Operators:** numbers for your own monitoring, such as Prometheus, at an address you choose with `metrics` under `[server]`:
  people and games, how long requests and rooms take, and whether the database and Valkey answer. They never say who anyone is.
- **Operators:** traces of how long each request took, sent to your own OpenTelemetry collector if you name one with `traces` under
  `[server]`. They never say who anyone is or which room they're in.
- **Operators:** templates to start your terms, privacy information and community rules from, and guides to branding and costs.
- **Find a game:** spaces can list games for people outside them to join, online or in person. You can search and filter them, save a search, put
  them in your calendar, see what you could play now, wait for enough people to play a game that needs nobody to run it, take a seat, ask for one or wait for one, and go to the game's room from its page. Whoever
  runs a game can let people in their space in at once, ask everyone questions, invite
  people by name or with a link, have some of those waiting stand by, see who has said they're still coming, and choose
  whether the seats of those who don't say so go to someone else. They're also shown how often someone has given up a seat late or not come,
  and you can see your own record. **Operators:** it's off until you set
  `online = "public"` under `[rooms]`, and [the guide](deploy/README.md#online-rooms) says what to have in place first.
- After a game online, people with an account can thank each other: for making people welcome, explaining things well, being a good
  sport or running the game well. Your profile says how many people thanked you, and not who. Whoever lists a game has a
  rounded count beside it.
- A space can make someone a trusted Narrator, and the games they list there say so. People new to listed games can have 2 listed
  and a chair in 3 at once, until they've played or run 3. Each space chooses how close to a listed game giving up a chair goes on someone's record: 24 hours unless
  it's changed.
- **News** of the games you run or are in: a chair kept for you, an invitation, an answer, a game that's near, moved or was taken down. You can have it by email too: straight away or once a day for each kind, with quiet hours, and a link in each email that stops them.
- **Following** whoever runs a listed game, or all of a space's games, puts their new ones in your news. A saved search can do the same. Nobody is told that you follow them.
- **Games that repeat:** list a game once, say it's played every one to four weeks, and the next one is listed by itself when this one starts. Move, change or call off one without the rest.
- **Regulars:** in a game that repeats, keep someone a chair every time. They take it by two days before, or it goes to whoever's next.
- **Listing the same game again:** keep what you've filled in for a game to start the next from, or share it with everyone who runs games in your space.
- **More about whoever runs a game:** each listed game leads to a page about its host, with what they say about themselves, what they've been thanked for, their links and their next games there. If you run games, write yours from the space's page. Moderators can hide what someone wrote.
- **Who can reach you:** choose who can send you messages, who can ask to be your friend, and who sees when you're in a game or which friends you share. Nobody is told what you chose.
- **Direct messages:** write to friends and people in a space you share, under Your messages. They're deleted after 30 days, and you can't send any while you're in an online game. You can report a message, take one back or block whoever wrote it.
- **Published setups:** publish a setup you've kept for everyone on your instance, without your name, and start a game from other people's. You can find them by
  name, game, players and how much their roles ask of people, or see the most played and liked. Once you've played one online you can like it. **Operators:** `published_setups = false` under `[packs]` turns this off.
- **Listing templates:** keep what a listing says to list a game again, share it with those who run games in your space, or publish it for everyone who lists games
  here, without your name or area.
- **Leagues:** a space can run seasons of games with standings, for its members who choose to join. Whoever opens a room there says whether its games
  count, and each gives a point for playing and two more for winning.
- **Messages from moderators:** a space's moderators can write to a member as its moderators, from the list of members. They all read the answer, and the member isn't told which of them wrote.
- **Friends:** ask someone in a space you share, or someone you played with online in the last 30 days, under Your friends. If they say no, you aren't told. Adults and minors can't be friends here.
- Voice in online rooms, where the instance has a voice server: with everyone, and in private with whoever the game lets you
  talk to. You can turn someone down for yourself or hold a key to talk, and the Narrator or a moderator can limit someone's voice
  for everyone. **Operators:** the Compose file can run the server, and [the voice guide](docs/operators/voice.md) says how.
- **Pack authors:** a module for polls: a question that isn't about a player, whose answer can decide what happens next. The
  [guide](docs/pack-authors/polls.md) has a plan to start from.
- When a game of team missions is over, the reveal says who harmed each mission.
- Everyone sees where a game's tracks stand, such as missions passed, throughout the game.
- **Pack authors:** a game can last several rounds, with points for each and a winner at the end. The
  [guide](docs/pack-authors/scores.md) has a plan to start from.
- **Pack authors:** a module for trials: whoever the vote chose defends themselves, and then everyone else says guilty, innocent or abstains.
  The [guide](docs/pack-authors/trials.md) has a plan to start from.
- **Pack authors:** cards can be dealt in stages, kept apart from a player's hand, and turn whoever holds one to another team without
  telling the table. The [guide](docs/pack-authors/cards.md#loyalty-dealt-in-stages) says how.
- **Pack authors:** actions in the claims module can cost coins, bring some in or take some from another player. The
  [guide](docs/pack-authors/claims-and-challenges.md#coins) says how.
- **Pack authors:** a module for decks and hands: it deals cards, and players choose which to give up. A track can count one kind of card.
  The [guide](docs/pack-authors/cards.md) has steps to start from.
- **Pack authors:** a module for claims and challenges: a player acts by claiming a role or card, and others can challenge the claim or
  block the action with one of their own. The [guide](docs/pack-authors/claims-and-challenges.md) has a plan to start from.
- **Pack authors:** modules for team missions: a leader who changes each round, teams that everyone votes on, helping or harming in
  secret, and tracks that can win the game. The [guide](docs/pack-authors/missions.md) has a plan to start from.
- At a real table, the Narrator can drag markers such as Silenced onto players on the circle.
- In person, teams can be spread around from an evening's second game, so people are a little less likely to be on the same team
  twice running.
- **Operators:** the pictures in a pack you add are shown on its role sheet and the role cards to print. You see each one before you
  add the pack. A pack a space adds for itself is played without them.
- **Operators:** lists and numbers are written as your instance's language does, and pages turn round for a language written right to
  left. No translation into one is included yet.
- **Pack authors:** a pack can have scripts, for calculations the ability language can't do. They're played online only, and an
  operator reads them before anyone plays the pack. A space can ask for one from its packs screen.
- Online games without a Narrator. Whoever opens the room can have the rules run Folk Werewolf, and play in it as the host. The
  host sees only what any player would. Most of the players can pause the game together, and someone else hosts if the host
  loses connection.
- **Pack authors:** a pack can let its games be run by the rules, without a Narrator, with settings of their own. The
  compiler refuses one that could get stuck.
- **Pack authors:** reading roles, night slots, votes and last shots can have a timer, with the setting `seconds`. When it
  runs out, the game goes on without whoever hasn't acted.
- Up to four people can run an online game together. The one who leads can hand the game over, even to a player, who
  gives up their seat. If the lead loses connection, a co-Narrator can take over.
- In an online game, the Narrator can give the seat of a player who's lost connection to someone who's waiting. They
  see everything that seat was told.
- Text chat in online rooms: one channel for the lobby, and the game's own, such as the werewolves' and each player's
  private line with the Narrator. The Narrator reads everything, and can take messages down or mute someone. Anyone can
  report a message. You can stop new messages being read out by a screen reader.
- **Operators:** chat messages go after 30 days. In rooms minors can join, links are plain text unless you
  list their sites under `[chat] links` in the instance file.
- The Narrator can pause a game, online or in person. Timers stop and nobody can answer until they carry on, but
  mistakes can still be put right. An online game pauses by itself when the Narrator has been gone for 30 seconds.
- Moderators can take down a chat message that was reported, and stop someone writing in chat for a number of days. A
  report of a message shows them what was said just before and after it.
- **Pack authors:** packs can say where players talk in online games: who reads each text channel, who writes in it
  and when. A pack that doesn't has a square, a channel for the dead and a private line with the Narrator.
- Spaces for teenagers only. **Operators:** they're off until you turn them on. First fill in the new checklist under
  Safeguarding in the console: who answers for young people's safety, how fast you look at urgent reports, and at least
  one operator or moderator who's been vetted. Adults can only be in one to help run it, once you've recorded that they've
  been vetted. The new `teens_only_staff` safety setting can narrow that to your own team. You can waive the checklist,
  and your Safety settings page then says so.
- Roles of your own: a space's owner can make up to 20, such as a greeter who only lets people in, choose what each one
  can do, and give them to people in the space or in one of its groups. Anything more than running games takes an adult.
  Owners can also call the usual roles something else on their space's pages.
- A photo of your own: accounts that are 18 or over can upload one for their profile, and only people who are 18 or over
  see it. The server keeps a small square copy and nothing else from the file. Anyone who sees one can report it, and
  the instance's team can take it down. **Operators:** this is on unless you turn it off, with the new `photos` safety
  setting. Read the [child-safety guide](docs/operators/child-safety.md) before you leave it on.
- Profiles: set your name, pronouns and a picture once, and rooms and spaces start with them. Choose one of twelve
  pictures or have one made from your name, and choose who sees your pronouns.
- Moderators can see the names an account has had in the past year, from a case about it. Each time is logged.
- The owners and admins of a space or a group can read what's been done in it: who changed roles, banned people, closed
  cases and so on.
- Operators can find spaces whose owner has gone or is banned, and make one of the members the owner.
- Whoever moderates a space or a group can ban someone from it, for a while or for good. They're out of its rooms at
  once, and told why and how to appeal. Another moderator there hears the appeal, and someone banned from a space can
  appeal once more to the instance's team.
- Spaces and groups deal with their own reports. Whoever moderates one finds them on its page, can warn someone
  or take them out of a room, and can pass a case up. Urgent reports still go straight to the instance's team, and
  so does anything a space's moderators leave for three days, or a report about one of them.
- Games in spaces and groups: whoever runs games there can open a room for its members, who find it on its
  page. It has the space's audience and rules, and nobody else can join, even with the link.
- Groups inside a space, for smaller circles such as a regular game night: open to everyone in the space, or
  joined by a link and hidden from the rest.
- Operators can choose what the app calls spaces and groups, such as "clubs" and "tables", in `[copy]`.
- Spaces: somewhere for a club or a group of friends. An adult with an account can make one, invite people by
  a link, and choose who helps run it. Set how many each account can own with `spaces_an_account` under
  `[limits]`: 5 unless you say, and with 0 only operators make them.
- An instance can write its own welcome for the home page and choose what the app calls the Narrator, in a
  file beside its instance file. Nobody else in a room can take that as their name.
- Emails have the instance's name, colours and links, as well as plain text. `hushfire-server mail-test`
  sends one to try the settings, and the console says whether the mail server answers. A slow mail server
  no longer holds up anything but sign-in codes, and those for 15 seconds at most.
- Operators can post an announcement that everyone sees, and warn people before they restart the server,
  under Console → Tell everyone. Everyone sees a countdown to the restart.
- A moderator has to be 18 or over, because they see reports of abuse. Someone younger who's one already
  stays until you take them out.
- Operators can add and remove moderators and auditors under Console, and read the audit log there.
  Auditors can read it too.
- Operators can turn off games their instance file enables, and turn them on again, under Console.
- Console opens on a dashboard for operators: reports and appeals waiting, and how many are late; people in
  rooms and games being played; and the server's version and whether its database and Valkey answer.
- Operators can change the instance's safety settings in the app, under Console. It says what loosening one
  exposes, and asks before it does. Opening a room offers the audiences in force, not the ones the app was
  built with.
- Before anyone makes an account, or opens or joins a room, the app links the instance's terms, privacy
  information and community rules, and says which it hasn't published.
- First start. A new instance is closed until its operator sets it up at `/setup`, with a code from the
  server's log: they make an account, choose the safety settings and open it. **When you upgrade,** an
  instance with accounts but no operator closes until you do this. `hushfire-server setup-code` prints a
  code.
- Fixed: on an instance with only passkeys or Discord, signing up now says why it was refused.
- Operators can download a case's evidence for the police or a reporting centre, and record whom they
  reported it to. Holding a case now keeps the details of the account it's about, even if that's deleted,
  and operators can find held cases once they're closed. People are told this before they delete an
  account.
- A guide for operators on child safety: what to prepare, what to do when an urgent report arrives, whom
  to tell and what to keep, and a template for assessing an instance's risks (`docs/operators`).
- A public Safety settings page on every instance, at `/safety`. It shows what the instance allows, where
  that's looser or stricter than the defaults, who runs it, and what they haven't published. Operators
  give their name in `[identity] operator`, and the server's log warns about what's missing.
- Limits on how many rooms one connection can open or join in an hour, and how many accounts it can
  make in a day, so nobody can flood an instance. Operators set them under `[limits]`; instances behind
  a proxy need `[server] client_address`. An account can make 30 reports in rooms in a day.
- An adult reported for child safety can't contact anyone under 18 outside games until a moderator has
  reviewed the report. They can still play, they're told why, and they can appeal. New safety settings
  cover this, and links, streaming and game history for players under 18, ahead of those features.
- Names and pronouns are checked as people open or join a room. One with a word that isn't allowed, or
  that could pass for a moderator or the Narrator, is refused with the reason, and anyone can ask a
  moderator to allow it. Rules are stricter with the preset for minors, and operators can add words of
  their own under `[names]`.
- Moderators can have someone choose another name. The old one is hidden at once, and they can appeal.
- Blocks. Someone with an account can block another from their name in a room. Neither can then join a
  room the other is in while signed in, and the other isn't told. The account page lists blocks and
  undoes them.
- Someone signed in now joins or opens a room as their account, instead of being asked afterwards.
- Moderation. The instance's team handles reports at `/moderation`: notes, warnings, removing someone
  from a room, bans and locking a room. Whoever it's done to is told why and can appeal, with or
  without an account, and reporters see what was decided. `hushfire-server team` says who's in the
  team. Closed cases are deleted after a year.
- Narrators can lock their room, so nobody else can join it.
- Reports. Anyone in an online room can report someone from their name, without anyone else being
  told, and anyone at all can use the form at `/report`. Operators read them with
  `hushfire-server reports`.
- The audit log shows tampering: its entries are chained, the server checks them every day, and
  `hushfire-server audit-check` compares them with a fingerprint kept earlier. What entries said is
  deleted after two years, or `[database] keep_audit_log_days`.
- Operators can start from a safety preset, `[safety] preset`: `flagship`, `adults-only` or
  `strict-for-minors`. Safety settings are now kept in the database, which follows the file at each
  start, and every change is in the audit log.
- People can download everything an instance keeps about their account, as a JSON file, from the
  account page. Deleting an account now deletes the notes it wrote as a Narrator too.
- A guest can sign in or make an account without leaving a room, and keep their place: any device
  signed in to the account can take it, and the device they joined on goes on working. Nobody else
  in the room is told.
- An account moves up to its next age band by itself once its birthday month has passed.
- The database holds blocks, reports, moderation actions and an audit log, ready for the features
  that will use them. The server's login can add to these records but not rewrite or delete them.
- Packs load from a folder or a zip as they are now (ADR 0043). `hushfire-scenario --pack` plays a
  pack's scenarios without any Rust or a build of the app, and says where a pack's mistakes are. A
  new pack or setup in `content/` becomes a game by itself, called by its pack's and setup's names.
  Games already released keep their ids.
- The in-person board's **Two Narrators** section, for games played with two Narrators: whom each
  player asks and whether that Narrator lies to them, in words, a button to switch a player, and
  the once-a-game swap with a confirm step.
- _Mistfall_ is played with two Narrators, one who lies: every player asks Narrator 1 until they
  choose otherwise, and the Narrator may swap the two once, in secret. Fenlight 0.9.0.
- Two Narrators, one who lies (ADR 0041): a rule a game can turn on, in which every player
  chooses in front of everyone which Narrator to ask, and whatever their abilities learn from the
  liar is false. The table is told at the start who tells the truth, and the Narrator can swap
  the two once a game, in secret or announced. Not in any game yet.
- The in-person board shows a death hidden from the table as "Dead, hidden from the table", and
  the Narrator can tell everyone from the seat's corrections, after confirming.
- _Mistfall_, Fenlight's third script, for 5 to 7 players: the Vigil-keeper's vigil goes on after
  it dies, the Mudlark cries out from the mud once it learns it died, and the Mist-weaver's
  victims die unseen until it lifts the mist. Instances offer it only if enabled. Fenlight 0.8.0.
- Modules in a phase hear each other's events and the Narrator's corrections (ADR 0042). A death
  the Narrator announces or reveals by a correction now raises `death-told`, and day actions
  update what each player is offered as soon as anything changes, such as a traveller given a role
  or a player executed mid-day.
- Hidden deaths: an ability can kill with `hidden: true`, and the table goes on seeing the player
  alive. With `victim: not-told` (the default) the player isn't told and their abilities
  malfunction; with `victim: told` they learn it privately. `reveal-deaths` tells the table, as does
  executing the player or the end of the game. Two presets use them.
- A death the table hasn't been told of changes nothing a player is offered or refused: votes,
  exiles, day actions and last shots go by who the table was told is alive, as the night already
  did. The rules, such as who has won, still go by the truth.
- The dead can act at night and by day: a dead player wakes for, and is offered, the abilities
  that work while dead (`dead-ok`), and nothing else. Abilities can act when a player learns they
  died, with the new `death-told` event, raised when the table is told of a death rather than when
  it happened.
- _Long Night_'s Bargainer's wish is written with `judge`: once the Narrator has granted or refused
  it and done what it takes, they may write down the wish and what they did, a note only they see.
  The Bargainer is told whether it was granted once they're done. Fenlight 0.7.0.
- When _Long Night_'s Powder-keg loses its game of hands, the Narrator chooses the three of the
  living the powder spares, with three drawn at random filled in for them. An ability that hears
  what a secret choice decides can leave a choice to the Narrator, where the phase's secret choices
  are set to ask them. Fenlight 0.6.0.
- A prompt can come with an answer filled in, such as a random draw, which the viewer sends as it
  is or changes first. Screens pick it to begin with on choose prompts.
- _Long Night_'s travellers, the Peddler and the Hangman's mate: roles the Narrator gives to
  players who join mid-game. In _Long Night_ the table may call for a traveller's exile, travellers
  count towards neither side's win, and the day ends with the day's voting. Fenlight 0.5.0.
- Rules engine foundation: identifiers, inputs, events with visibility, the game log, the three
  layers, the module interface, phase plans and a toy game.
- Server shell: typed instance configuration, Postgres migrations, and health checks, with a
  container image and Docker Compose.
- Web app shell: an installable app with instance theming, translation, display settings and the
  table screen on sample data.
- Folk Werewolf, the first official game: villager, werewolf, seer, protector and hunter, dealt
  by hand and led by a Narrator, with scenarios that play whole games. The standard library gains
  inspect, protect and attack night abilities and a last-shot module.
- Folk Werewolf 0.1.1 adds the wise woman, an optional village role in a setup of her own: once a
  game, at night, she may ask the Narrator one yes-or-no question, which they answer truthfully
  and note down for themselves. Instances offer it as `werewolf-wise-woman` if enabled.
- Ability language: triggers, selectors, conditions, values, effects and constructs for writing
  roles, with about 30 presets, load-time checks and cascade limits.
- Rhai chosen as the pack scripting language (ADR 0018).
- Coding standards, governance, support and changelog for contributors.
- Setup and dealing module: count tables, role constraints, seat rules, random, hand and mixed
  deals, the Narrator's review before the reveal, and players confirming they've seen their role.
- Day modules for the standard library: a day clock with deadlines the Narrator or host can
  pause, extend and restart; nominate-and-vote or a vote between players, with ballot visibility,
  order, passing threshold, ties, skipping, changing votes, nomination limits, dead players' votes
  and vote weights as settings; and end checks that find a winning team.
- Pack compiler: packs written in a safe YAML subset (or JSON) compile to canonical JSON with a
  fingerprint, checked phase plans, pinned dependencies, translation completeness and release
  version checks. Every problem is reported at once with its file, line and a suggested fix.
- Night order module: ordered and simultaneous nights, padded wakes, priority tiers and results
  held until public release points, with a property test that timing never depends on hidden
  state.
- Scenario runner: readable scenario files that play a game and say what each person should and
  shouldn't see, checked live, rebuilt from the log and with their inputs re-run. See
  `docs/pack-authors/scenarios.md`.
- Abilities in packs: a role's file lists what it does, so a new role needs no engine change. An
  ability can react to any death, only to being voted out, or only to other deaths. The limits so
  far are in ADR 0020. Compiled packs are now format 2.
- In-person games: a Narrator runs a whole game of Folk Werewolf from one device, with no internet.
  The app asks before it updates.
- Online rooms: open one as the Narrator, send people the link, and play a whole game, with each
  person seeing only what they may know. A dropped connection comes back to where it was. Off by
  default (`[rooms] online` in the instance file).
- Ages and audiences for online rooms: everyone gives their month and year of birth before they
  open or join a room, and only an age band is kept. Nobody under 13 gets in. Each room is for
  everyone 13 and over or for adults only, chosen when it opens, and checked on every way in. The
  new `[safety]` section sets the minimum age and the audiences offered, and `[rooms] audience` the
  default (ADR 0022).
- What to tell: as soon as a player is told something, the Narrator's board shows it, with the
  gesture to give at a real table and a card to show them. Packs word the gestures as
  `gesture-{fact}` messages. The Narrator can turn it off in the board's settings.
- Sign-in is limited per connection, not only per address: a connection can have only so many
  email codes sent, and give only so many wrong codes, recovery codes or passkeys, before it waits.
  Operators behind a proxy set `[server] client_address`.
- The account page shows roughly where each session was last used, on instances that name a place
  database in `[server] place_database`.
- Travellers: when the Narrator gives a newcomer one of the setup's drop-in roles, the whole table
  is told the role, and only its side stays secret. Exile, a vote setting, can only be called on
  a traveller, and the players are offered only travellers to call.
- Online rooms take people during a game: someone who follows the invite link watches the public
  table until the Narrator seats them from the room's waiting list. The Narrator can also move a
  player or take one out mid-game, as at a real table.
- Accounts (ADR 0026). Guests still play invite games without one. An instance can offer sign-in
  by an emailed code and link (which needs `[mail]`), by passkey, or through Discord
  (`[accounts] methods`, `[discord]` and `DISCORD_CLIENT_SECRET`). Sign-in and account screens
  come with them.
- Each tenant's data is kept apart in the database by row-level security.
- Rooms and the in-person board play any game the instance offers in `[content] enabled_games`,
  and games are worded in `[content] default_locale`, falling back to English.
- Fenlight, a conformance pack for trying the Narrator's tools, with two setups. Low Tide is a
  short script with the Narrator's picks and its own wording. Long Night takes 5 to 10 players
  and has fifteen characters so far, among them the Tollbearer, who keeps a doubled vote if
  the wisp kills it, the Bargainer, who chooses each night whether tomorrow's votes are secret, and
  the Powder-keg, who plays a game of hands in a phase of Long Night's own.
- The role sheet: players at a real table open it by QR code from the board. It lists the setup's
  roles, the rules the setup shows, and its drop-in roles apart, for players who join later.
- The Narrator's records on the in-person board: notes, kept on the device for 30 days, a claim
  history, madness verdicts, statement verdicts and a secret word with a count of each time it's
  said.
- Secret simultaneous choices: live-or-die, team polls, a game of hands, pointing, and countdown
  pointing that reveals itself when its time runs out.
- Live games show their seats as a circle or a list, on the Narrator's board and in online rooms.
- Mid-game seats at a real table: the Narrator seats someone new, moves a player or takes one
  out, and can give a newcomer one of the setup's drop-in roles, on the side the Narrator
  chooses.
- Invite links preview well in chat apps, with the instance's `[icons] social_preview` picture.
- A guide for players and Narrators, in `docs/players`.
- For pack authors:
  - roles can belong to categories and change the setup's counts while in play (`adjusts`);
  - setups can say who learns whose role, team or category at the reveal (`knows`);
  - setups can add phases and exits to the pack's plan, list the rules their games show
    (ADR 0031), and list drop-in roles for players who join mid-game (ADR 0034);
  - night turns can ask several things, the Narrator included;
  - abilities can be used by day, can see and change the day's voting, can make a day's ballots
    secret, and can hear what a secret choice decided;
  - games can end by category, by count or by an ability's result;
  - a role that gains an ability mid-game wakes for its owed first night, and borrowed abilities
    wake in the night order (ADR 0024);
  - prompts can ask for free text (screen format version 2), and modules hear their own timers
    (ADR 0030);
  - the `judge` statement and the `narrator-judged` preset, for abilities the Narrator carries
    out at night or by day;
  - the Narrator's note on a judged ability, which only they see: `judge: { note: required }`
    makes it how they say it's done, and it's optional otherwise;
  - the night can run game abilities as the game's own turns, asking the Narrator what a holder
    would be asked (ADR 0032);
  - a vote's `outcome` can announce who it chose instead of executing them, and exile is a show
    of support that kills without executing;
  - a vote setting lets abilities grant the dead nominations and votes (`dead-abilities`).
  - abilities can say who may vote and what a vote takes to pass (the `may-vote` and `needed`
    queries). Both are told to the table when they change anything.
  - setups can set module settings on the pack's phases, for their games only (ADR 0036). Packs
    compile to canonical format 7.
  - the end check can leave travellers out of its rules (`travellers: leave-out`): seats whose
    drop-in role the table was told aren't counted among the living or on their team.
  - scenarios can seat someone mid-game (`Narrator seats Zed after Ana`) and give them a drop-in
    role (`Narrator gives Zed the drop-in role drifter on team seekers`).
  - tests show a day action killing a living neighbour if the other living neighbour agrees, as
    _Long Night_'s Peddler will.
  - setups can replace a pack phase's exits, for their games only (ADR 0038). Packs compile to
    canonical format 8.
  - abilities can let a seat nominate again after the day's execution (the
    `nominations-after-execution` query). The day's voting then goes on for that seat alone, and
    everyone is told who may nominate (`voting-resumed`).
  - a night turn can ask another seat, such as for its consent (ADR 0039). That seat answers on
    its own screen, or the Narrator answers for it, and only they learn it was asked.
- For developers: simulated players that play rooms over the network, and a development build's
  Narrator can fill empty seats with them. See `CONTRIBUTING.md`.
- Players' phones for in-person games: the Narrator can open the game on the board to phones
  through a room link. Each phone shows only its own seat and answers there, the game still runs
  on the board, and phones say to ask the Narrator while the board is away. The board backs the
  game up, encrypted with a backup code only it shows, and another device can carry on with the
  link and the code.

### Changed

- The compiler checks each pack against its last release, so a pack that changes more than a
  patch does needs a new version number and release notes (ADR 0011).

- The in-person board keeps its game in IndexedDB, which has room for long games. A game saved
  by an earlier version moves there the first time the board opens.
- Every instance needs Valkey. Set `VALKEY_URL`, with its password: the server won't start
  without it, and isn't ready while Valkey is down. The Compose file runs it.

- Upgrading deletes online rooms opened before the age screen, since nobody in them was asked
  their age.

- One instance file brands both the server and the web app. The web build reads the server's
  TOML file (`HUSHFIRE_INSTANCE_CONFIG`), which gains icons, a starting theme and night and day
  colour overrides. `apps/web/instance.config.json` is gone.
- Player and public views say when something was learned as a step on that viewer's own
  timeline instead of a log batch number, so the numbers no longer let a player count hidden
  night actions, other players' private results or corrections.

### Fixed

- **Going back further** says which player was told something in each step. Exact rules keep their numbers inside the panel, and tick boxes, sliders and voice settings take the theme's colours.
- **Operators:** the app can be built when the instance file has a `[packs]` section.
- An in-person game opens again at once, even when the device is busy saving.
- The web app builds from an instance file that has a `[discord]` section.
- The server test that plays a whole game of _Low Tide_ no longer fails about half the time. Its
  Narrator, which plays at random, could give out other roles before the reveal and leave no wisp,
  so the game ended at the first dawn. It now reveals the deal as dealt.
- Each online room connection holds 4 KiB for reading instead of 128 KiB, so a game of 12 takes
  about 1.5 MiB less of the server's memory.
- A drop-in role's night steps were left out, since it isn't on the published role list. A drop-in
  role the table was told a seat holds now wakes from the next night on.
- At a hand deal, the Narrator's bluff picks can no longer take every role a sleepwalker-style
  seat could believe it holds. The bluffs are offered once each such seat has a belief, and if a
  seat must believe a role already picked as a bluff, that bluff is drawn again.
