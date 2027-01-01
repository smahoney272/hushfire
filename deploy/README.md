# Running an instance

This folder holds what you need to run the Hushfire server: a container image with the app in it, a Docker
Compose file for a small instance and an example instance configuration.

Every instance runs three things: the server, Postgres and Valkey. The Compose file starts all
three. [Voice in rooms](../docs/operators/voice.md) needs a fourth, which it can start too. Rooms can also
[talk on Discord](../docs/operators/discord.md).

## Quick start

From the repository root:

```sh
docker compose -f deploy/compose.yaml up --build
```

Then open `http://localhost:8080`. If it doesn't open, `http://localhost:8080/health/ready` says whether the server
can reach its database and Valkey.

A new instance is closed until you [set it up](#first-start).

The Compose file's passwords are for local use, and only the machine it runs on can open the site. Do what the next
part says before you let anyone else in.

## On the internet

You need a machine with a public address, and a name such as `play.example.org` that leads to it.

1. **Copy the settings.** `deploy/.env` holds passwords, so keep it to yourself.

   ```sh
   cp deploy/.env.example deploy/.env
   cp deploy/instance.example.toml deploy/instance/instance.toml
   ```

2. **Fill in `deploy/.env`:** the name in `HUSHFIRE_DOMAIN`, and a different password on each of the three lines that ask for
   one. `openssl rand -hex 32` makes a good one. Do it before the first start: the database keeps the passwords it was made with.
3. **Make the instance yours** in `deploy/instance/instance.toml`. Under `[server]`, set these two, then change
   [everything people see](../docs/operators/branding.md):

   ```toml
   public_url = "https://play.example.org"
   client_address = "x_forwarded_for"
   ```

4. **Open ports 80 and 443** to everyone, TCP, and 443 UDP as well if you can. Keep the rest closed.
5. **Start it.** From a release's bundle, with its images:

   ```sh
   docker compose -f deploy/compose.yaml pull
   docker compose -f deploy/compose.yaml up --no-build -d
   ```

   From the source, building them here, which takes a while:

   ```sh
   docker compose -f deploy/compose.yaml up --build -d
   ```

The `https` profile, which `.env.example` turns on, runs [Caddy](https://caddyserver.com) in front of the server. It gets a certificate for your name from Let's Encrypt or
ZeroSSL and renews it. If the site doesn't open, `docker compose -f deploy/compose.yaml logs proxy` says why. It's usually that the
name doesn't lead to the machine yet, or that port 80 is closed.

- **Voice and backups** are profiles too. Add them to `COMPOSE_PROFILES`, as in `COMPOSE_PROFILES=https,voice,backups`, once you've read
  [the voice guide](../docs/operators/voice.md) and [the backups guide](../docs/operators/backups.md).
- **If you have a proxy already,** leave out `https` and point yours at `http://127.0.0.1:8080`. It has to pass WebSockets on, and add
  the address each request came from to `X-Forwarded-For`.
- **To change the instance file later,** edit it and run `docker compose -f deploy/compose.yaml restart server`. Open rooms carry on.

`deploy/try.sh` starts an instance like this one on your machine, checks that it works, and deletes it. Run it after changing anything in this folder.

## First start

Nobody can open a room or make an account until your instance has an operator. The server logs a code to
become one:

1. Find the newest line with `this instance isn't open yet` in the server's log. With Compose, that's
   `docker compose -f deploy/compose.yaml logs server`.
2. Open `/setup` on your site, and enter the code from that line. Whoever has it can become an operator,
   so keep it to yourself. It works for a day.
3. Make an account, or sign in if you have one, and become the operator.
4. Choose the safety settings, check what your site says about itself, and open it.

A server that stays up logs a new code each day, and so does restarting it. If you can't get to the log,
`hushfire-server setup-code` prints one.

- **Upgrading:** an instance that already has an operator stays open. One with accounts and no operator
  closes until you do this. Rooms already open go on.
- **Without accounts,** there's nothing to set up, so the instance is always open. Read its reports with
  the [`reports` command](#reports).

## Local development

For day-to-day work, `deploy/compose.dev.yaml` exposes Postgres on `127.0.0.1:5432` (using the
persistent `db-data` volume) and Valkey on `127.0.0.1:6379`, and provides a cached Linux Rust dev container (`server-dev`) for
`hushfire-server`. Run everything from the repository root:

```sh
pnpm dev
```

By default `pnpm dev` starts Postgres, Valkey and `server-dev` in Docker (with persistent Cargo cache
volumes), runs `hushfire-server seed`, and launches `@hushfire/web` natively on `:5173`. Set
`HUSHFIRE_DEV_SERVER=native` to run `hushfire-server` directly on the host instead. Use
`pnpm dev:down` to stop containers without deleting `db-data`, or `pnpm dev:reset` to wipe only
`db-data` and re-seed from scratch.

You can also invoke database maintenance commands on the server binary directly:

- `cargo run -p hushfire-server -- migrate`: apply pending SQLx migrations, as the owner of the
  tables, and exit.
- `cargo run -p hushfire-server -- audit-check`: check the audit log ([below](#the-audit-log)).
- `cargo run -p hushfire-server -- reports`: list the reports waiting, or read one
  ([below](#reports)).
- `cargo run -p hushfire-server -- team`: list the instance's team, or change it
  ([below](#reports)).
- `cargo run -p hushfire-server -- setup-code`: print a code to set the instance up with
  ([above](#first-start)).
- `cargo run -p hushfire-server -- seed`: apply migrations, run the idempotent development seeder
  (`crates/hushfire-server/src/seed.rs`), and exit.

## Configuration

The server reads one TOML file, named by `HUSHFIRE_CONFIG`. Start from
[`instance.example.toml`](instance.example.toml): its comments explain each field. The format is
versioned (`version = 1`), and the server refuses files with unknown fields, so a typo is an error
rather than a silently ignored setting.

| Environment variable     | Purpose                                                                      |
| ------------------------ | ---------------------------------------------------------------------------- |
| `HUSHFIRE_CONFIG`        | Path to the configuration file. Default: `instance.toml`.                    |
| `DATABASE_URL`           | The server's Postgres login. Overrides `database.url`.                       |
| `DATABASE_MIGRATION_URL` | The tables' owner, to migrate. Overrides `database.migration_url`.           |
| `VALKEY_URL`             | Valkey URL, with its password. Required. See below.                          |
| `SMTP_URL`               | SMTP server for email, with its password, when `[mail]` says smtp.           |
| `DISCORD_CLIENT_SECRET`  | The Discord application's secret, when there's a `[discord]`.                |
| `DISCORD_BOT_TOKEN`      | The token of its bot, when `[discord] bot` is on.                            |
| `LIVEKIT_API_SECRET`     | The LiveKit server's API secret, when there's a `[voice]`.                   |
| `HUSHFIRE_LISTEN`        | Address to bind, such as `0.0.0.0:8080`. Overrides the file.                 |
| `HUSHFIRE_APP`           | Folder with the web app, to send it. The container image sets it.            |
| `HUSHFIRE_NODE_ADDRESS`  | Where the instance's other servers reach this one, when there's a `[nodes]`. |
| `HUSHFIRE_NODES_KEY`     | The key the instance's servers share, when there's a `[nodes]`.              |
| `RUST_LOG`               | Log filter, such as `info` or `hushfire_server=debug`.                       |

Everything users see (name, icons, links, theme, enabled games) comes from the file. The same
file brands the web app: the server puts your name, icons and colours in it when it starts. Pictures named in `[icons]`
come from beside the instance file, so `brand/icon.svg` is in a `brand` folder there. The server also serves the public part as
JSON at `GET /api/instance`. Only the public sections are ever sent to browsers; `[instance]`, `[server]`, `[database]`, `[mail]`, `[discord]`, `[voice]`, `[names]` and
`[limits]` stay on the server.

### Your own words

You can write your own welcome for the home page, and choose what the app calls the Narrator, such as
"Game Master", and what it calls spaces and groups, such as "clubs" and "tables". Copy [`copy.example.ftl`](copy.example.ftl) beside your instance file as `copy.en.ftl`,
change it, and name it in the instance file:

```toml
[copy]
en = "copy.en.ftl"
```

Then restart the server. It refuses to start with a mistake in the file, and says what's wrong.

- **Nobody else in a room can take your word for the Narrator as their name.** It can't be a word for your
  own team, such as "Moderator" or "Admin".
- **The games' own words don't change,** so role descriptions and some prompts still say "Narrator".

## Tell people who you are

Every instance has a public page at `/safety`, linked from every other page
([ADR 0051](../docs/adr/0051-safety-settings-page.md)). It lists your safety settings, says where they're
looser or stricter than Hushfire's defaults, and can't be turned off. Read yours before you invite
anyone.

It also names whoever runs the instance, from `[identity] operator`, and links your terms, privacy
information, community rules and contact from `[links]`. It says which of those are missing, and so does
the server's log each time it starts. People are also told before they make an account, or open or join a
room, and it links your terms, privacy information and community rules there. Your country's law may require some of them.

Before you open to people you don't know, [assess the risks](../docs/operators/risk-assessment.md) and
[prepare for a report about a child's safety](../docs/operators/child-safety.md), which can mean
registering with someone first.

## Accounts and email

Guests can always play private invite games. Accounts are on when `[accounts] methods` names a way
to sign in ([ADR 0026](../docs/adr/0026-accounts-and-sign-in.md)): `"email"`, one message with a
code and a link; `"passkey"`, the device's screen lock or a security key; and `"discord"`, through
Discord's own sign-in page.

- **Email sign-in needs `[mail]`.** Set `provider = "smtp"` and `SMTP_URL`, such as
  `smtps://user:password@mail.example.org`, read only from the environment because it holds the
  password. `provider = "log"` writes each message to the server's log instead. It's for
  development, and the server refuses it unless `public_url` is a localhost address. See
  [sending email](#sending-email).
- **Passkeys belong to `public_url`'s domain name.** The server refuses passkeys at an IP address.
  Change the domain later and every passkey stops working, so choose it first. An instance with
  passkeys and no email gives each new account ten recovery codes, since nobody here can give an
  account back.
- **Discord sign-in needs a Discord application.** At
  <https://discord.com/developers/applications>, make one, open **OAuth2**, and add the redirect
  `<public_url>/sign-in/discord`, such as `https://play.example.org/sign-in/discord`. Put its
  **Client ID** in `[discord] client_id` and its **Client Secret** in `DISCORD_CLIENT_SECRET`, which
  is read only from the environment. The server asks Discord only who someone is (the `identify`
  scope), never their email address. A Discord account with no email here gets ten recovery codes.
- **Sessions are cookies sent only over HTTPS,** so serve the instance over HTTPS (browsers make an
  exception for localhost). Requests that change an account must come from `public_url`'s own origin,
  so set it to the address people really use.
- **Nobody can be handed an account they've lost.** Email is its own recovery, and accounts without
  email get recovery codes. If someone loses every way in, the account is gone; you can delete or
  ban it, never give it to whoever asks.
- **Deleting an account waits seven days.** It's signed out and hidden at once, signing in again
  cancels it, and the server deletes it, with its sign-in methods and sessions, once the wait is
  over.
- **Make backups expire, within 35 days unless you've told people otherwise.** A deleted account is
  in every backup made before it went, so it's only gone when they are. Restoring one brings back
  accounts deleted since: delete those again.
- **People can download their own data** from the account page, so nobody has to ask you for it. It
  leaves out reports about them and moderators' private notes. If someone asks for more, that's for
  you to answer as your local law says.
- **Sign-in is limited per connection as well as per address.** One connection can have 10 email
  codes sent in an hour, to any addresses, and can give 10 wrong codes, recovery codes or passkeys
  in 15 minutes before it has to wait. Signing in that works isn't counted, so a club on one
  venue's Wi-Fi can all sign in at once. IPv6 addresses are counted by their `/64`. These are fixed.
  How many accounts it can make in a day is yours to set, with [the other limits](#limits).
- **Tell the server where addresses come from.** By default it uses the connection's own address.
  Behind a proxy, every request then seems to come from the proxy, so one person's wrong codes
  would lock everyone out, and everyone would share one connection's [limits](#limits). The server
  warns in its log if it sees a proxy's header it isn't reading. Set `[server] client_address = "x_forwarded_for"` to use the last
  address in `X-Forwarded-For`, which your proxy adds, but only if the server can't be reached
  except through that proxy: anyone who reaches it directly can write the header.
- **Show roughly where each session is.** The account page lists where someone is signed in, by
  device. With a place database it also shows roughly where each session was last used, such as
  "Leeds, United Kingdom", so people can spot a session that isn't theirs. Download a city
  database in the MaxMind DB format, such as DB-IP's free
  [IP to City Lite](https://db-ip.com/db/download/ip-to-city-lite) (CC BY 4.0: credit DB-IP on your
  site) or MaxMind's [GeoLite2 City](https://dev.maxmind.com/geoip/geolite2-free-geolocation-data)
  (needs a free account), and name the `.mmdb` file in `[server] place_database`. A country
  database works too, and shows only the country. Update it monthly. The server reads it once at
  start and won't start if it can't. Only the place's name is kept, never the address.
- **Be stricter for some countries.** The console's safety settings have a page for countries whose people get stricter ones.
  An account gets the country of the connection it's made from, which needs the same place database, and its owner can
  correct it. No country's law is built in, so check what yours and your players' ask for.

## Sending email

The server sends sign-in codes, notices about accounts, and what moderators decide. Any SMTP server works.
Unless you already run one, use a mail provider, because mail from a new server at home or on a rented
machine often goes to spam or is refused.

1. Sign up with a provider that sends transactional email over SMTP, and verify your domain there. It
   gives you **SPF** and **DKIM** records to add to your DNS. Add a **DMARC** record too. Without these,
   many people's codes go to spam.
2. Set `[mail] from` to an address at that domain, such as `Lantern Club <play@example.org>`, and
   `provider = "smtp"`.
3. Set `SMTP_URL` in the environment. Encode any `@`, `:`, `/` or `%` in the username or password, such as
   `%40` for `@`:
   - `smtps://user:password@mail.example.org` for port 465, encrypted from the start.
   - `smtp://user:password@mail.example.org:587?tls=required` for port 587, which switches to encryption
     and refuses to go on without it. Don't leave `tls=required` out, or the password is sent in the clear.
4. Send yourself a test. It needs only the `[mail]` settings, and says why if it can't:

   ```sh
   hushfire-server mail-test you@example.org
   ```

**Turn off your provider's open and click tracking.** It rewrites sign-in links and tells the provider
who opened what. The server's own messages have no pictures or trackers.

The emails use your instance's name, day-theme colours and links. The console's dashboard says whether the
mail server answers, and the server's log says why if it doesn't. **Your provider sees the address and
contents of every email,** including what moderators write to people, so name it in your privacy information.

## Valkey

Every instance needs Valkey. It holds short-lived sign-in secrets, rate limits and, if you run
[more than one server](#more-than-one-server), which of them each room is on
([instances.md](../docs/design/instances.md#parts-and-providers)).

- **Set `VALKEY_URL`,** such as `redis://:password@valkey:6379`. It's read only from the
  environment, never the file, because it holds the password. `redis://` and `valkey://` both
  work.
- **The server won't start without it.** It connects when it starts, and stops with an error
  naming Valkey's address if Valkey doesn't answer or refuses the password. Once running,
  `/health/ready` answers `503` while Valkey is down, and the server reconnects when it's back.
- **Keep it private, with a password.** The Compose file publishes no Valkey port and sets
  `--requirepass` from `VALKEY_PASSWORD`. If you run your own, do the same.
- **No TLS yet.** `rediss://` URLs are refused, so run Valkey on a private network beside the
  server.
- **It needs no backups.** It holds nothing that can't be rebuilt, so the Compose file gives it no
  volume.

## Source code link

`links.source_code` is required. The AGPL asks that users of a network service can get the
source code it runs, so point it at your fork if you have changed the code.

## Endpoints

| Path                           | What it does                                                        |
| ------------------------------ | ------------------------------------------------------------------- |
| `GET /health/live`             | `200` while the process runs. Use it for restarts.                  |
| `GET /health/ready`            | `200` when the database and Valkey answer, `503` if either doesn't. |
| `GET /api/instance`            | The instance's public configuration, for branding the app.          |
| `POST /api/rooms`              | Opens a room. Only with `[rooms] online` on, like those below.      |
| `POST /api/rooms/{id}/people`  | Joins a room's lobby.                                               |
| `PUT /api/rooms/{id}/backup`   | Keeps an in-person game's encrypted backup, up to 4 MiB.            |
| `GET /api/rooms/{id}/backup`   | Gives the backup back to the game's Narrator.                       |
| `POST /api/rooms/{id}/restore` | Restores an in-person game on another device, with its backup code. |
| `GET /rooms/{id}/ws`           | A room's WebSocket.                                                 |

## Monitoring

Set `[server] metrics` to an address, such as `127.0.0.1:9464`, and the server gives numbers at `/metrics` there, in the format
[Prometheus](https://prometheus.io/docs/introduction/overview/) reads. It's off unless you do
([ADR 0110](../docs/adr/0110-metrics.md)).

| Number                                       | What it is                                                              |
| -------------------------------------------- | ----------------------------------------------------------------------- |
| `hushfire_database_up`, `hushfire_valkey_up` | 1 while each answers, 0 if not                                          |
| `hushfire_people_in_rooms`, `hushfire_games` | People connected to a room, and games being played                      |
| `hushfire_rooms_open`                        | Rooms in the server's memory                                            |
| `hushfire_room_update_seconds`               | How long a room takes to do something and tell everyone in it           |
| `hushfire_http_requests_total`               | Requests, by route, method and how they were answered                   |
| `hushfire_http_request_seconds`              | How long requests take                                                  |
| `hushfire_database_connections`              | Connections to the database, and with `_idle`, those that aren't in use |
| `hushfire_info`                              | The version that's running                                              |

- **Keep the address private.** It asks for no password. In Docker, use `0.0.0.0:9464`, don't publish the port, and have your monitoring join
  the same network.
- **They're totals.** They never name a person or a room. In a small group, the number of people in rooms may still tell you who's playing.
- **They don't count reports,** or requests to do with them, so nobody learns of a report about themself here. For an alert when an urgent one comes in, watch the server's log ([how](#reports)).
- **Worth an alert:** either `_up` at 0, no answer at all, and most room updates taking longer than a quarter of a second.

### Traces

To see where the time goes when something is slow, set `[server] traces` to an [OpenTelemetry](https://opentelemetry.io/docs/collector/) collector's address,
such as `http://collector:4318`, and the server sends it a trace of each request and each time a room updates ([ADR 0112](../docs/adr/0112-traces.md)). It's off
unless you do.

- **They hold no names, rooms or addresses:** only the kind of request, how it was answered, when, and how long it and the database took.
- **Reports and moderation are left out.**
- **The server sends to `/v1/traces` there, as JSON over HTTP.** Any collector that takes OTLP over HTTP can read it, and it can pass traces on to whichever service you use.
- **Playing never waits for it.** If the collector can't be reached, the log says so once and those traces are lost.

## Online rooms

Rooms are off by default. `[rooms] online = "invite_only"` lets anyone who can reach the instance
open a room, and anyone sent its link join.

`online = "public"` does that and adds **Find a game**, where people list games for strangers to join. It needs accounts ([Accounts](#accounts-and-email)). Read this before you turn it on:

- **A space lists games only if those who run it say so.** Its Narrators can then list one. The space's own page and members stay private.
- **Only people with an account see listings,** and only games for their age. Someone under 18 can't list a game unless you allow it, and neither can an account less than a day old.
  Both follow `[safety]`.
- **Games in person are only for spaces that are for adults.** A listing says the town or part of a city, and only people with a seat are shown the address.
- **A game's room opens 15 minutes before it starts,** for people with a seat alone. An account less than a day old can't use voice in it.
- **Anyone can report a listing,** and your moderators can hide one. Strangers meet here, so have moderators in place first.

`feed = true` with that lets anyone read which games are listed at `/api/feed`, without an account, so that another site can show them. It's off unless you turn it on. Then each space
chooses whether its games are in it. It says what a game is, when it starts and the space's name, and never who runs it. Games in person, games run by under-18s and those of teens-only spaces
are left out. [ADR 0150](../docs/adr/0150-public-feed-of-listings.md) has everything it says.

A listing is deleted a day after its game starts, with the seats and notes in it. [ADR 0113](../docs/adr/0113-public-listings.md) and
[ADR 0116](../docs/adr/0116-joining-a-listed-game.md) have the reasons.

Everyone gives their month and year of birth before they open or join a room. The server keeps only
their age band (13–15, 16–17 or 18+) and that they declared it, and deletes it with the room.
Nobody under 13 gets in, on any instance. Each room is for an audience: mixed (13 and over) or
adults only. Whoever opens a room chooses, from what `[safety] audiences` offers, and
`[rooms] audience` is the default. `[safety] minimum_age` can raise the youngest age to 16 or 18,
and `[safety] preset` chooses where every safety setting starts. The server keeps the settings in
its database, takes changes from the file each time it starts, and writes each in the audit log.
The screen gives no hint of where the cut-offs are. A device that's refused for being too young
can't try again for a day, which is a speed bump and not a wall: ages are declared, not checked.

**Console** in the app shows operators which reports and appeals are waiting, how many people are playing,
and whether the server's database and Valkey answer. Operators can change every safety setting there too, and it applies at once. Loosening
one says what that exposes and asks first. Once anything is changed there, the server ignores the file's
`[safety]` section.

**Adults can upload a photo for their profile unless you turn that off,** in the console. Only people who say they're 18 or over see them. Nobody checks a photo before it's shown, so read
[the child-safety guide](../docs/operators/child-safety.md) first ([ADR 0060](../docs/adr/0060-uploaded-photos.md)).

Read [safety.md](../docs/design/safety.md) before opening rooms to people you don't know.

Put [a proxy with HTTPS](#on-the-internet) in front of the server: a device proves who it is with a key sent over the
connection. Then set `[server] client_address`, so the [limits](#limits) below can tell people apart.

A room is deleted, with the names in it, `keep_days` days after it was last used. `keep_chat_days` is how long what people write is
kept, and `keep_minors_games_days` how long people can look back on a game that anyone under 18 could be in. A space can choose
less. If you change them, change your privacy notice too. The database
holds the secrets of every game being played online, so treat its backups the same way.

A Narrator running a game in person can open a room so players use their phones
([ADR 0037](../docs/adr/0037-in-person-relay-and-backup.md)). The game runs on the Narrator's
device. The server passes each player's screen on, and keeps a backup that the device encrypts
with a key the server never sees, so it can't read in-person games.

### Limits

`[limits]` in the file sets how much one connection can do, and how many spaces one account can own, so
nobody can flood the instance
([ADR 0050](../docs/adr/0050-rate-limits.md)):

| Setting             | Default | What it limits                                               |
| ------------------- | ------- | ------------------------------------------------------------ |
| `rooms_an_hour`     | 30      | Rooms opened, including those for an in-person game          |
| `joins_an_hour`     | 300     | Tries at joining a room, whether or not they got in          |
| `accounts_a_day`    | 50      | Accounts made, by any way of signing in                      |
| `recaps_an_hour`    | 300     | Recaps opened by their link, or stepped through              |
| `packs_an_hour`     | 60      | Game packs sent to be read or added                          |
| `spaces_an_account` | 5       | Spaces one account can own. With 0, only operators make them |

Everyone on one Wi-Fi network usually shares a connection, so raise these before a convention or a
large club night. When a connection reaches one, the server's log says which, and people there are
told to wait or use another connection. Nobody already in a room is affected. Counts are kept in
Valkey: restarting the server doesn't clear them, but restarting Valkey does.

## Database logins

The server reaches Postgres with two logins, and keeps each brand's data apart with row-level
security ([ADR 0027](../docs/adr/0027-tenancy.md)):

- **The owner** owns the tables and runs the migrations. Give its URL in
  `DATABASE_MIGRATION_URL`. It needs to create tables, and to create the `hushfire_server` role
  the first time, if you haven't.
- **The server's login** is what the server serves as. Give its URL in `DATABASE_URL`. It must
  belong to the `hushfire_server` role, own nothing, and be neither a superuser nor have
  `BYPASSRLS`. The server checks this on every connection, and won't start if it doesn't hold.

[`postgres/server-login.sql`](postgres/server-login.sql) makes the server's login. Run it once as
the owner, with the login's name and a password:

```sh
psql "$DATABASE_MIGRATION_URL" -v login=hushfire_app -v password='…' \
  -f deploy/postgres/server-login.sql
```

The Compose file does this for you when it first creates the database. If your database was made
before the server had a login of its own, run the line above, or `pnpm dev` does it for the
development database.

Every row belongs to a tenant: the brand this deployment serves, `[instance] tenant` in the file,
`main` unless you name another. Version 1 serves one per deployment.

## Reports

People report someone from inside a room, or with the form at `/report`, which works whether or not
rooms and accounts are on. Your team handles reports at `/moderation`, which needs accounts to be on.

The first operator joins when the instance is [set up](#first-start). Anyone else joins the team once
they have an account. Operators add and remove moderators and auditors under **Console → Your team**.
Making or removing an operator takes a command. Give their email address, or the account's id from the
data they can download:

```sh
hushfire-server team ada@example.org operator
```

A role is `operator`, `moderator`, `auditor`, or `none` to take them out. A moderator has to be 18 or
over, by the age they gave, because they see reports of abuse; one from before this rule stays until you take
them out. With nothing after it, `team` lists
everyone. Operators can also take over a case, act on someone in the team, and hold a case. An auditor reads the audit log
at `/console/log`, to check what operators and moderators do, and can't see reports.

- **Look within a day at urgent reports** ([what to do](../docs/operators/child-safety.md)): a child's safety, threats of real harm, and intimate
  images shared without consent, which the law may give you 48 hours to remove. The server also
  writes `an URGENT report was made` to its log as a warning, so you can have your monitoring alert
  you. Others are due in 72 hours, and appeals in 14 days. The list says when each is overdue.
- **Sign in when you play.** The team never sees cases from a game they were in, but the server can
  only tell if they were signed in to their place in it.
- **Have two people in the team if you can.** Someone else decides an appeal, if there's anyone else
  to. On your own, you decide it, and the person is told so.
- **Names:** the server refuses names and pronouns with words that aren't allowed, and people can ask you
  to allow one, such as a surname. Others it lets in and shows you, as a case nobody reported. Allowing
  a name lets anyone use it, and doesn't allow the word in other names. You can also have someone choose
  another name. Add words of your own, or take away ones that are fine for your group, under `[names]`
  in the instance file. The list that comes with Hushfire is only in English.
- **What people are told:** whoever something is done to is shown what, why and how to appeal, on
  screen, and by email if their account has an address. A private note is only for the team.
  Reporters see whether anything was done, and the words you close the case with. Nobody is told who
  reported them.
- **A banned account** can't play, but can sign in to see why, appeal, and take or delete its data. A
  ban or a removal doesn't stop someone coming back signed out: lock the room too.
- **People can block each other themselves,** from the same place they report someone. There's no screen
  that shows you blocks. One only works between accounts, while both are signed in.
- **Closed cases are deleted after a year,** unless an operator holds them, such as for the police,
  or an appeal is waiting. A hold also keeps a copy of the details of the account the case is about, even
  if that's deleted. Say so in your privacy information.
- **Handing a case over:** an operator can download a case's evidence, and record whom they reported it to.

Without accounts, read reports with `hushfire-server reports`, which lists the ones waiting, urgent
ones first, and shows one with its evidence if you give its id. They can't be closed that way. Don't
read one from a game you're playing in. Every report anyone reads is noted in the audit log.

## The audit log

What moderators and operators do is kept in an audit log, for `[database] keep_audit_log_days` days
(two years unless you change it). Each entry carries a fingerprint of the one before, so a changed or
missing entry shows. The server checks the log when it starts and every day, and writes either `the
audit log is intact` or an error to its own log.

Someone with the owner's database login could replace the whole log and its fingerprints. To catch
that, keep a fingerprint each day somewhere the server can't reach. This prints the latest:

```sh
hushfire-server audit-check
```

Give it one you kept earlier, and it also checks that everything up to then is as it was. It fails,
saying which entry is wrong, if not:

```sh
hushfire-server audit-check 184:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08
```

## More than one server

One server is enough for most instances. A second one lets you update without stopping games, and shares the work
([ADR 0170](../docs/adr/0170-rooms-on-several-servers.md)). Nobody has run an instance like this in earnest yet.

1. **Give them the same instance file, database and Valkey.** Add a `[nodes]` section, with where each listens for the others:

   ```toml
   [nodes]
   listen = "0.0.0.0:8081"
   ```

2. **Give each its own address,** which the others reach it at, in `HUSHFIRE_NODE_ADDRESS`, such as `http://10.0.0.11:8081`. No two can be the same.
3. **Give them all one key,** in `HUSHFIRE_NODES_KEY`. Make it with `openssl rand -hex 32`.
4. **Put them behind one address,** with any load balancer that passes WebSockets on. It can send anyone to either server. Have it check
   `/health/ready`.

- **Keep the `listen` port on your private network,** as you do Valkey's. The key keeps others out, but what the servers say to each other isn't
  encrypted, and it includes what each player is privately told.
- **To update, replace one server at a time.** Everyone in its rooms is dropped for a moment and comes back on another. The changelog says if an
  update can't be done this way.
- **If one dies,** its rooms open on another within about 15 seconds.
- **Each has its own [numbers](#monitoring),** for your monitoring to add up. The console adds up people and games.
- **Set `database.max_connections` for them together,** since each server has that many.

## Backups

The Compose file can make an encrypted backup every day. [How to turn it on, and how to restore one](../docs/operators/backups.md).

## Restarting and updating

Before you restart the server, warn people under **Console → Tell everyone**. Every page then counts down
to the time you give, 10 minutes ahead unless you change it, so they can finish what they're doing. This
doesn't restart anything: do that yourself when the time comes. Rooms and games carry on where they were,
and a countdown that ran out while the server was down gets another minute. The warning goes once
the server is back, if it starts no more than 5 minutes early.

You can post an announcement to everyone in the same place.

**The console says when there's a newer release,** and whether it fixes a security problem. It asks the project's site when an operator opens it, at
most once a day, and says nothing about your instance, though GitHub sees the address it asks from. `check = false` under `[updates]` stops it.

To update, [make a backup](../docs/operators/backups.md), read the release's notes, and put its images in `deploy/.env`. Then pull and start them:

```sh
docker compose -f deploy/compose.yaml pull
docker compose -f deploy/compose.yaml up --no-build -d
```

Going back to an older version isn't supported, because the database has moved on: restore the backup if you have to.

**To check that an image is the project's,** with [cosign](https://docs.sigstore.dev/cosign/system_config/installation/):

```sh
cosign verify ghcr.io/smahoney272/hushfire-server:1.2.0 \
  --certificate-identity https://github.com/smahoney272/hushfire/.github/workflows/release.yml@refs/tags/v1.2.0 \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
```

## Database migrations

Migrations are built into the server. With `database.migrations = "on_startup"` (the default) the
server applies any pending ones when it starts, as the owner. Set it to `"manual"` if you'd rather
apply them yourself with the `migrate` command.
