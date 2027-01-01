# Instances

This section describes what it takes to run Hushfire:

- what an instance is, and how it holds communities (tenancy);
- configuration;
- branding;
- the operator console;
- hosting, from one machine to a large community;
- updates and versions;
- cost targets;
- an operator's duties;
- the flagship;
- linking instances, later.

It's written for contributors, and is the basis for the operator guide. Read it with
[ADR 0004](../adr/0004-whitelabel-instances.md), which makes branding instance configuration,
the [design overview](README.md#decisions-so-far), which settles cost (decision 3) and tenancy
(decision 4), and [safety.md](safety.md), which makes each operator the owner of its safety rules.
Hosting cost estimates are in [docs/operators/costs.md](../operators/costs.md).

## At a glance

- **An instance is one deployment, run by one operator,** with one configuration and one main
  address. Communities live inside it as spaces.
- **Version 1 serves one brand per deployment.** Every record already carries a tenant ID, so one
  deployment can later host several branded communities without a data migration.
- **Configuration has two homes:** a versioned file for what's needed to start and to build the
  app, and settings in the database for what operators change while running, edited in an
  operator console and written to the audit log.
- **Branding** is the file's identity, icons, links, colours and copy, never code changes.
- **One machine is enough to start.** Docker Compose runs the server, Postgres and Valkey, with
  voice optional. Larger instances add app nodes and voice nodes. The app tier keeps no state.
- **Updates** are signed releases with migrations built in. Operators can warn tables before a
  planned restart.
- **Cost targets** are checked by load tests: about €100 a month for a hobby instance with voice,
  and about €600 for a 1,000-player community.
- **Nothing leaves an instance** except through the providers its operator configures. There's no
  telemetry.

## 1. What an instance is

- **One deployment, one operator, one configuration file and one main address.** The operator is
  the provider the law binds ([safety.md](safety.md)), and the person who answers for the
  instance.
- **An instance holds spaces.** A space is a community's own area, with its own moderators,
  members, rules, games and settings, inside the instance's brand
  ([community.md section 2](community.md#2-spaces-groups-and-roles)). Most groups that want "our
  own place" need a space, not an instance.
- **Accounts belong to an instance.** One account can be in many of its spaces. Another instance
  is a separate site with separate accounts, until instances can be linked (section 11).
- **In-person play needs no instance at all** once the app is installed: the board runs offline on
  one device.

## 2. Tenancy

The overview settled that every record carries a tenant ID. ADR 0004 left the model open: one
deployment per brand, one deployment serving many brands, or a shared directory across instances.

- **Version 1: one brand per deployment.** The tenant ID is always the instance's own, as the
  server already does with rooms (`tenant = 'main'`). Self-hosters get the simplest possible setup,
  and spaces cover communities that don't need their own brand.
- **Designed for many brands later.** Every record, cache key, queue and log line carries the
  tenant ID, and every query filters by it, tested from the start. Configuration is looked up per
  tenant, even while there's only one. That's what lets a later version serve several branded
  communities, each with its own address, from one deployment ("hosted communities" in the later
  pipeline) without moving any data.
- **What a hosted community would own** when that comes: its own address, identity, theme, copy,
  links, enabled games and safety settings, and its own accounts. The deployment's operator would
  still be the provider in law, so the tenant model has to settle who answers for what before it's
  built.

## 3. Configuration

### Two homes

| Lives in                            | What                                                                                                                       | Why                                                                         |
| ----------------------------------- | -------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------- |
| **The file** (TOML, versioned)      | Address, database and providers; identity, icons, links, theme and copy; enabled games; which sign-in methods exist        | Needed to start the server or to build the app, and kept in version control |
| **The database** (operator console) | Safety settings and presets, whether sign-ups and rooms are open, packs and their review, announcements, the instance team | Changed while running, by people who don't edit files, and audited          |

- **The file stays as it is today**
  ([deploy/instance.example.toml](../../deploy/instance.example.toml), named by
  `HUSHFIRE_CONFIG`): versioned (`version = 1`), validated on start, with unknown
  fields refused, and migrated when the format changes, like game definitions.
- **Enabled games are the games people can start** (`[content] enabled_games`), by their ids in
  the games' catalog, such as `werewolf` and `low-tide`. A game's id is its pack's and its setup's,
  as in `werewolf-wise-woman`, except for the first few
  ([ADR 0043](../adr/0043-the-games-come-from-the-packs.md)). The Narrator picks one when they
  open a room or start a game at a real table, and it can't be changed afterwards. With more than one, the first is chosen to begin with. Ids the
  app doesn't have are skipped, and with none it has, the instance offers Folk Werewolf alone.
  _Low Tide_ is a conformance script, for trying the Narrator's tools, so an instance offers it
  only if it names it.
- **Online rooms are off until the file turns them on** (`[rooms] online = "invite_only"`)
  ([ADR 0021](../adr/0021-online-rooms.md)). Everyone answers the age screen first, and
  `[safety]` sets the minimum age and the audiences rooms can have
  ([safety.md section 2](safety.md#2-ages-and-audiences)).
- **Secrets never go in the file.** Database URLs, provider keys and mail passwords come from
  environment variables or secret files.
- **`[limits]` sets how much one connection can do** ✓: the rooms it can open and join in an hour, and
  the accounts it can make in a day ([ADR 0050](../adr/0050-rate-limits.md)).
- **Console settings are typed and audited.** Each change goes in the audit log
  ([safety.md section 8](safety.md#8-the-audit-log)), and safety settings feed the public Safety
  settings page.
- **The file starts the safety settings** ✓. `[safety]` names a preset and can set the minimum age
  and audiences over it, so an instance can be set up without clicking through the console. It's
  followed at every start until someone changes a safety setting in the app. From then on the file
  has no say in them, and the server's log says so. That way the file still works while there's no
  console, and never quietly undoes what was changed in one.

## 4. Branding

ADR 0004 makes everything that identifies an instance configuration. What's built today: identity,
icons, links, attribution and colour overrides that are checked for contrast.

- **Colours, not stylesheets.** Operators change the theme's tokens, and the server won't start with any that
  fail the contrast rules ([ADR 0005](../adr/0005-accessibility.md)). There's no custom CSS, so a brand can't break accessibility or the game's hidden-state
  rules on screen.
- **Copy overrides** ✓**.** An instance can replace a small, listed set of app text per language: the
  welcome on the home page, and what the Narrator, spaces and groups are called. It's a Fluent file beside the configuration, named in `[copy]`
  ([deploy/copy.example.ftl](../../deploy/copy.example.ftl)), and like the rest of the brand it's read
  when the server starts. The server needs it too, because nobody but the Narrator can take what the
  instance calls them as a name. It can't be what the instance's team is called, such as "Moderator",
  so nobody mistakes a game's Narrator for someone who handles reports. The games' text stays theirs,
  from their packs and the standard library, so a role's description still says "Narrator".
- **Branded everywhere it shows:** the app manifest and icons, emails, social previews and the
  Safety settings page are generated per instance. A link pasted into a chat app previews with the
  instance's name, description and `icons.social_preview` picture, and never with anything about
  a room.
- **The app picks up a new brand without a rebuild** ✓ ([ADR 0172](../adr/0172-serving-the-app.md)). One build is for every
  instance. The server puts the brand into the page as it sends it, so the first screen is right at once and
  offline too. An instance can still build an app of its own.
- **"Powered by Hushfire"** is shown by default and can be hidden. The source code link can't be
  removed, because the AGPL requires it.

## 5. The operator console

A screen in the app for the instance team, with access limited by role.

- **First start** ✓ ([ADR 0053](../adr/0053-first-start.md))**:** whoever has a one-time code from the
  server's log becomes the first operator at `/setup`, then chooses the safety settings. It shows the
  sign-in methods and which links are missing, which are changed in the file. Until it's done, sign-ups
  and rooms stay closed.
- **Dashboard** ✓, at `/console`**:** what's waiting for the team and how long it has waited
  ([safety.md section 5](safety.md#5-moderation)), people in rooms, games being played, the version, and
  whether the database and Valkey answer. It shows only totals, and an operator's leave out reports about
  them. It says whether a newer version is out too. Voice minutes are still to come.
- **Safety settings** ✓, at `/console/safety`, with presets, the guard rails and the public page
  ([safety.md section 1](safety.md#1-who-owns-the-rules)).
- **Games** ✓, at `/console/games`: which of the games the file enables are offered. The file sets the
  most there can be; the console can only narrow it, and leaves at least one. It keeps what's turned
  off, so a game added to the file is offered. If the file comes to enable only games that are off, it has
  the last word and they're offered. Rooms and games that have started carry on. A device with no
  connection offers what its app was built with.
- **Packs** ✓ ([ADR 0100](../adr/0100-installing-packs.md)), at `/console/packs`: operators check and install
  packs that don't come with the app, and remove them. Their games are offered besides those the file
  enables, and can be turned off like them. Those who run a space add packs for that space alone, at
  `/spaces/{space}/packs`, unless the instance file says not. A space can ask for its pack to be
  offered to everyone (overview decision 6). It waits there for an operator, who installs it or says why not. Packs with scripts wait there too, for the space that wants them.
- **The instance team** ✓ ([ADR 0054](../adr/0054-the-team-in-the-console.md)), at `/console/team`:
  operators add and remove moderators, who have to be 18 or over, and auditors. Making or removing an operator takes the server's
  own command.
- **Safeguarding** ✓ ([ADR 0062](../adr/0062-teens-only-spaces.md)), at `/console/safeguarding`: the checklist for
  teens-only spaces, and which adults have been vetted.
- **The audit log** ✓, at `/console/log`, for operators and auditors
  ([safety.md section 8](safety.md#8-the-audit-log)).
- **Announcements and planned restarts** ✓, at `/console/notices`. One announcement at a time, up to 280
  characters of plain text, for a set time or until it's removed. It shows at the top of every page, in
  games too. People can hide it on their device, and the next one shows again. Restarts are in section 7.

## 6. Hosting

### Shapes

| Shape         | What runs                                                                                | For                                       | Rough cost a month                                            |
| ------------- | ---------------------------------------------------------------------------------------- | ----------------------------------------- | ------------------------------------------------------------- |
| **Small**     | One machine: the server, Postgres and Valkey, with voice optional, from the Compose file | A club, a test instance, a hobby flagship | €20 to €45 on a small VM; ~€100 with voice on a dedicated box |
| **Community** | Two app nodes, Postgres with a standby, Valkey, two voice nodes, backups                 | Around 1,000 players online at peak       | ~€600 to €650 on dedicated servers                            |
| **Large**     | More of each, with load balancing and monitoring                                         | 20,000 at peak                            | ~€5k to €6k; a funded operation                               |

The figures are research 04's estimates for audio on dedicated servers. Metered clouds cost several
times more, mostly in data transfer, and managed voice costs more than the rest of the stack at
every size.

### What the project ships

- **A container image** for the server, with the app in it, signed, for each release.
- **The Compose file** ✓ for a small instance, with optional voice and a reverse proxy for HTTPS.
- **The operator guide:** setup, backups and restores, scaling to the community shape, and the
  duties in section 9.
- **Not yet:** Kubernetes charts or cloud templates. They're welcome from the community, and can
  become official when someone maintains them.

### Parts and providers

- **Postgres is required.** It holds accounts, rooms, saved games and the audit log.
- **Valkey is required on every instance,** for presence, rate limits and routing rooms between
  nodes, as [ADR 0001](../adr/0001-tech-stack.md) says. One code path runs everywhere, so what's
  tested is what every instance runs, growing from one app node to two needs only a `[nodes]` section
  and a key ([ADR 0170](../adr/0170-rooms-on-several-servers.md)), and
  rate limits survive a restart. It's one small container, and the Compose file keeps it off the
  public network, with a password.
- **Voice:** none, self-hosted LiveKit (recommended), LiveKit Cloud, or the Discord bot. The file
  chooses.
- **Email** ✓ is needed only for email sign-in and notifications. An instance using passkeys or Discord
  alone can run without it. It goes through any SMTP server, which mail providers offer, so there's
  nothing to build for each provider and it's easy to change. A message has the instance's name, colours
  and links, in HTML and in the same words as plain text. It loads nothing from anywhere, so nobody is
  told who opened it. The server gives up on a message after 15 seconds, and only someone waiting for a
  code waits for it.
- **HTTPS is required in front of the server,** through the proxy in the Compose file or the
  operator's own.

### Backups

- **The database holds every game's secrets and everyone's personal data,** so backups are
  encrypted, and the guide covers restoring them. ✓ The Compose file makes one a day, to a public key whose other half isn't on the server
  ([ADR 0171](../adr/0171-encrypted-backups.md)).
- **Backups expire,** 35 days by default, so a deletion is complete within that time. The privacy
  information says so. ✓

### Logs and metrics

- **Logs never contain game secrets, message text or personal details.** They use IDs, and a test
  checks the log output of a whole game.
- **Metrics** ✓ are served on a private address for the operator's own monitoring, off by default
  ([ADR 0110](../adr/0110-metrics.md)).
- **Traces** ✓ can be sent to the operator's own OpenTelemetry collector, off by default ([ADR 0112](../adr/0112-traces.md)).

## 7. Updates and versions

- **Releases follow semantic versioning,** with a changelog, and security fixes are released for
  the latest minor version.
- **Database migrations go forwards only** and are built into the server. They run on start by
  default, or by hand ([deploy/README.md](../../deploy/README.md)).
- **Apps and servers of different versions** are handled by the screen format's version number
  ([screen-format.md section 4](screen-format.md#4-versions)).
- **A warning before a planned restart** ✓. The operator says when in the console, 10 minutes ahead by
  default, and can move it or call it off. Every page counts down to it, the board and the player
  screens too, so tables can finish their phase. A screen reader hears it at first, then at 5 minutes, at
  1 minute and when it's due. **It only warns people:** the operator restarts the server. A
  deadline that runs out while the server is down gets another minute, and everyone returns to their
  table afterwards. The warning goes once a server starts within 5 minutes of the time or after it, or
  15 minutes after the time if none does.
- **Open apps ask for these once a minute** (`GET /api/notices`), so they work outside rooms and add
  nothing to a game's traffic. Each server answers from what it read up to 10 seconds ago, so many
  people asking costs one query. An instance with more than one
  app node can update one node at a time, and needs no warning.
- **Checking for updates** ✓ ([ADR 0173](../adr/0173-releases-and-update-checks.md))**:** the console asks the project's release feed whether a newer version
  exists. That's the only outgoing request an instance makes on its own, and the operator can turn
  it off.

## 8. Cost targets

Overview decision 3 asks for cost-efficient design, checked by load tests. These are the targets
the load tests start from. The first measurements set the final numbers.

- **Game traffic:** about 1 MB per player-hour, because each player receives only what they may
  see.
- **Idle rooms use no memory.** They're saved and reloaded when someone returns.
- **Memory per running game:** at most 1 MB for a 12-player game, outside voice.
- **Games per core:** at least 200 players in text games on one core.
- **Voice:** about 0.045 GB per player-hour for audio. Video is opt-in and low-resolution by
  default, because it costs 15 times as much bandwidth.
- **Whole-instance budgets:** a small instance with voice runs on one ~€100 dedicated machine, and
  a 1,000-player community on ~€600 a month (section 6).

A short load test on every pull request fails if a change makes traffic or memory more than 10%
worse. Players per core and the time to update screens are measured nightly
([testing.md](testing.md#load-tests)).

## 9. An operator's duties

[safety.md](safety.md) covers safety and moderation. Beyond that:

- **Source code:** the link is required, and must point at the code the instance runs, including
  any changes (AGPL section 13). The server won't start without it.
- **Terms, privacy information, community rules and a contact:** the server's start-up,
  first start and the console all warn until they're set ✓. The Safety settings page shows
  what's missing ✓. They don't stop an instance running, in keeping with the operator owning these
  choices, but the age screen says what's missing before anyone makes an account, or opens or joins a room ✓.
- **Templates** ✓**:** the operator guide has [starting templates](../operators/README.md) for terms, privacy information and community rules, clearly marked as not legal advice.
- **People's data rights:** players can download their data and delete their account from the
  app. Retention follows [engine.md section 8](engine.md#8-storage-and-retention) and the
  instance's settings.
- **Where data goes:** an instance sends data only to the providers its operator configures
  (email, voice, Discord, sign-in) and, if left on, the update check. There's no telemetry to the
  project.

## 10. The flagship

The project's own instance shows what Hushfire's defaults look like in practice.

- **It runs the best-practice defaults** from safety.md, with teens-only spaces off until it has a
  vetted team (overview decision 10).
- **It starts small:** one dedicated machine with self-hosted voice, about €100 a month, paid for
  by donations through a transparent host (overview decision 9).
- **Its operator is named** on its Safety settings page, as UK law expects of a service with UK
  users.
- **It grows into the community shape** as usage and donations allow.

## 11. Linking instances (later)

A shared directory or federation, so public games aren't split across instances, is in the later
pipeline. To keep it possible:

- **IDs are globally unique,** and an account's full identity includes its instance's address.
- **Nothing assumes a username is unique across instances.**
- **Public listings can be offered as a feed,** if the operator turns it on, so a future directory
  can gather them without full federation. Each space chooses whether its games are in it
  ([ADR 0150](../adr/0150-public-feed-of-listings.md)).

## Testing

- **Tenancy:** every query, cache key and queue is scoped by tenant, checked by tests that run two
  tenants side by side and look for anything crossing over.
- **Configuration:** the fixtures shared by the server and the app (already in place), migrations
  between file versions, and refusal of unknown fields and failing colours.
- **Logs:** a whole game's log output holds no secrets, message text or personal details.
- **Load:** the cost targets in section 8, as [testing.md](testing.md#load-tests) describes.
- **Updates:** a restart in the middle of a game returns every table to where it was, with
  deadlines held.
- **The Compose file** starts a working small instance in CI, as the server shell does today.

## Next steps

1. **The operator console's first start and the required-links warnings** ✓, so a new instance is safe to open.
2. **Settings in the database** ✓, typed and audited, starting with the safety presets.
3. **Valkey in the server and the Compose file** ✓, with the online tests running against it. It holds rate limits, and which server each room is on.
4. **The load-test harness** ✓ and the first measurements, to set the cost targets.
5. **Release pipeline** ✓: signed images, the changelog and the update feed.
6. **An ADR** ✓ for the tenancy model in version 1 ([ADR 0027](../adr/0027-tenancy.md)): one brand per deployment, designed for many.
7. **The operator guide,** written with each of these.
