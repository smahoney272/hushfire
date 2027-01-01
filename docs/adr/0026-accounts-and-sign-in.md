# 0026. Accounts and sign-in

- Status: Accepted
- Date: 2026-12-18

## Context

Overview decision 7 settles what accounts are for: guests play private invite games, while public
play, spaces and homebrew need an account. A guest can turn into an account, in-person players need
none, and sign-in is by email (a one-time link or code), passkeys or Discord, each turned on by the
operator. [community.md section 1](../design/community.md#1-accounts-and-profiles) adds profiles,
and [safety.md](../design/safety.md) adds what an account carries for safety: the age band, how age
was given, the month and year of birth so the band rolls over, and a rough country.

None of that says how. This ADR settles sessions, how a WebSocket is signed in, each sign-in method,
several methods on one account, recovery, a guest becoming an account mid-room, deleting an account,
and the tables. It was decided together with tenancy ([ADR 0027](0027-tenancy.md)) and safety
([ADR 0028](0028-instances-own-safety-rules.md), [ADR 0029](0029-one-policy-engine.md)), because
they share tables.

Already true today ([ADR 0021](0021-online-rooms.md)): a guest's device holds a random key, the
server keeps only its SHA-256, and the key travels in the first message on a connection, never in an
address. Cookies were turned down for rooms, because another site could then open a connection as
the player.

## Decision

### Sessions

- **A session is a random 256-bit token, and the server keeps only its SHA-256,** in Postgres, as it
  does for device keys. Signing out deletes the row, so a session ends at once everywhere it's
  checked. No signed tokens (JWTs): they can't be taken back before they expire.
- **The browser holds it in a cookie the page's script can't read:** `HttpOnly`, `Secure`,
  `SameSite=Lax`, named with the `__Host-` prefix. A bug that lets someone run script on the page
  can act while the person is there, but can't carry the session away.
- **A WebSocket is signed in with a ticket, not the cookie.** The app asks the server for a ticket
  over an ordinary same-origin request, which the cookie signs in. The ticket is random, single-use
  and lasts 30 seconds, and the app sends it as the first message on the connection, exactly where
  a device key goes today. Another site can't get a ticket, because it can't read the answer. The
  server also refuses a ticket on a connection whose `Origin` isn't the instance's own address.
- **Sessions last 30 days from last use,** and at most a year. The account's settings list each
  session (device kind, rough place from the connection, last used) and can end any of them or all.
  Changing sign-in methods offers to end the others.
- **State-changing requests also check `Origin`,** as the defence against cross-site requests that
  `SameSite=Lax` doesn't cover.

### Sign-in methods

The file says which methods exist (`[accounts] methods`), as instances.md section 3 already puts it.
The server refuses to start with accounts on and no method, and with email on and no mail provider.

- **Email: one message with both a link and a code.** The code is 8 characters from an alphabet
  without lookalikes, single-use, valid for 15 minutes, and allowed 5 tries. The link carries the
  same secret, for people reading mail on the same device. The code is for everyone else: an
  installed app, a different phone, a screen reader user who'd rather type. The server keeps only a
  hash of the secret. Asking for a code always answers the same way, so it never tells anyone
  whether an address has an account. Rate limits per address and per connection live in Valkey
  (`SAF11`).
- **Passkeys through `webauthn-rs`** (MPL-2.0, already allowed by `deny.toml`). It's the established
  Rust relying-party library, and it's used only in the server, an AGPL area, so the licence
  direction holds. Passkeys are discoverable, so signing in needs no name typed first.
- **Discord through OAuth 2 with PKCE,** asking only for the `identify` scope: Discord's user id,
  name and avatar, and never the email address. The `oauth2` crate (MIT or Apache-2.0) does the
  exchange. Discord tells us nothing about age, so a Discord sign-up answers the same age screen as
  anyone (safety.md section 6).
- **An instance without email** runs on passkeys, Discord or both. It loses the easiest recovery,
  and the console says so.

### Several methods on one account

- **An account has any number of sign-in methods,** each a row naming its kind and its subject: a
  normalised email address, a passkey credential, a Discord user id. A subject belongs to at most
  one account on an instance.
- **Methods are added only while signed in.** Two accounts are never joined because an email
  address or name matches, since that's how accounts get taken over.
- **The last method can't be removed,** and adding or removing one is told to the account by every
  other method it has.

### Recovery

- **Email is its own recovery.** Losing a passkey or Discord access is fixed by signing in by email
  and adding a new one.
- **Accounts without email are offered ten recovery codes** when they're made, shown once, kept as
  hashes, each single-use. The app also urges a second method.
- **Operators can't hand an account to someone who asks for it.** A person who has lost every
  method has lost the account. This closes the most common takeover, persuading a volunteer that
  you're the owner. An operator can still delete the account, or ban it, as with any account.
- **More ways to recover can come later,** if real communities need them. Each would get its own
  ADR, weighed against the takeovers it opens.

### A guest becomes an account

- **A guest can make an account without leaving their seat:** from the room, at any time. The
  room's person row gains the account's id, and their seat stays theirs. Seats froze the profile
  when the game began (community.md section 1), so nobody at the table sees anything change.
- **The new account answers the age screen again,** because accounts keep the month and year and a
  guest's room didn't. If the account's band is older than the seat's, the seat keeps the younger
  one until the room ends, and the account's own band follows the usual rule: moving to an older
  band needs a moderator or a stronger check (safety.md section 2). Signing up can't be used to
  become older mid-room.
- **The guest's device key is kept for the room,** so a device that hasn't signed in yet still
  reconnects to its seat.
- **Someone already signed in joins as their account**
  ([ADR 0047](0047-blocks-between-accounts.md)), so only a guest has this to do.
- **A place is one account's, and an account has one place in a room.** A device signed in to the
  account, with no key for the room, takes that place with a ticket.
- **The board of an in-person game isn't a seat** ([ADR 0037](0037-in-person-relay-and-backup.md)),
  so no account can have it. Only the backup code moves it to another device.

### Downloading an account's data

- **One JSON file, from the account page,** at any time and again before deleting. It holds the
  account, its sign-in methods, sessions, places in rooms, the notes it wrote as a Narrator, when it
  blocked someone, the reports it made, and what moderators did to it.
- **It has the month and year of birth.** No screen shows them, but they're the person's own, so
  their copy has them. The answer is never cached.
- **It never says what the person isn't meant to learn:** that someone reported or blocked them,
  what a moderator noted privately, or what the game hides from them.
- **It never names anyone else,** by name or by account id. An id would link one person across
  rooms where they use different names. So it says when someone was blocked, not who, and leaves
  out a report's evidence, which is mostly other people's words.
- **A new table that names an account fails a test** (`tests/account_data.rs`) until someone has
  decided whether it belongs in the file and what deleting the account does to it.

### Deleting an account

- **Deleting starts at once and finishes after seven days.** The account is signed out everywhere,
  its profile and name are hidden, and it can't be found. Signing in within the seven days cancels
  it. This guards against someone who took over an account deleting it, and against regret.
- **What's deleted then:** the account and its sign-in methods, sessions, profiles and pictures,
  its seat links (so replays show "former player", [ADR 0014](0014-seats-and-retention.md)), its
  free text, blocks it made, its friendships and its direct messages.
- **A name in a room is the room's.** It was given on joining, before or without an account, and the
  game may still be going on, so it stays until the person leaves or the room is deleted. The room
  no longer says which account it was. The account page says this before deleting.
- **What stays, as safety.md says:** evidence in open reports and anything under a legal hold, for
  as long as each needs; and audit-log entries, with the person's details replaced by a placeholder
  once the log's retention period ends. A report the person made stays open, with them shown as a
  former account.
- **Backups expire after 35 days** (instances.md section 6), so the deletion is complete when the
  last backup holding it does. The privacy information says so, and the account's own data
  download (`ACC5`) is offered before deleting.

### The tables

Every table carries `tenant`, and every key and reference includes it ([ADR 0027](0027-tenancy.md)).

| Table              | Holds                                                                                                             |
| ------------------ | ----------------------------------------------------------------------------------------------------------------- |
| `accounts`         | Id (random UUID), created, deletion due, born (month and year, never shown), age band, how age was given, country |
| `account_methods`  | Account, kind (`email`, `passkey`, `discord`), subject, added, last used                                          |
| `passkeys`         | Method, the credential as `webauthn-rs` stores it, a name the person chose                                        |
| `sessions`         | Token hash, account, created, last used, expires, device kind                                                     |
| `email_challenges` | Secret hash, address, expires, tries left                                                                         |
| `recovery_codes`   | Account, code hash, used                                                                                          |
| `profiles`         | Account, name, pronouns and who sees them, picture, photo. Names in spaces are in `scope_members`                 |
| `photos`           | Account, a small copy of a photo they uploaded ([ADR 0060](0060-uploaded-photos.md))                              |
| `past_names`       | Account, space (if any), name, until: readable only by the instance's team ([ADR 0059](0059-profiles.md))         |

A room's `room_people` row gains a nullable account id. The game log still refers only to seats.

## Consequences

- Rooms and accounts share one way of signing in a WebSocket: a secret in the first message. The
  guest key and the account ticket are two kinds of that message.
- A script injected into the page can't steal a session, though it can still act during one.
  Content Security Policy remains the defence against injection itself.
- Every request that needs an account reads one Postgres row. Valkey can cache it later if load
  tests say so.
- People who lose every method lose their account. The sign-up screen and the operator guide say
  so plainly, leaving room for more ways to recover later.
- `ACC2` builds sign-in, `ACC4` the guest's move to an account, and `ACC5` downloading and deleting.
  Each new table gets the two-tenant test from ADR 0027.
- The age screen keeps the month and year for accounts, so the month and year types in `safety/ages.rs`,
  which can't be logged, are stored for the first time. They're kept in their own column and never
  sent to any screen.

## Alternatives considered

- **The session token in the app's own storage, sent in the first message like a device key.** One
  mechanism for everything, and it works the same in the installed app. But a script bug anywhere
  in the app could copy a session that lasts a month. A room key reaches one room for a few weeks,
  an account reaches everything.
- **The cookie on the WebSocket itself, with an `Origin` check.** Fewer moving parts, but it's the
  cross-site WebSocket risk ADR 0021 turned down, guarded by one header check alone.
- **Signed tokens (JWTs).** No database read per request, but signing out or banning can't take
  effect until the token expires, and the key becomes something to rotate.
- **A link only, or a code only.** A link alone fails when mail is read on another device, and in
  installed apps. A code alone is slower for everyone else.
- **`passkey-rs`.** Mostly a client and authenticator library, with a smaller relying-party story.
- **Writing the WebAuthn checks ourselves.** Too easy to get subtly wrong.
- **Joining accounts by matching email.** Convenient, and the usual way accounts are taken over.
- **Operators resetting accounts on request.** Kinder to people who lose everything, but a
  volunteer can't verify who someone is, and it's the most common way in for an attacker.
- **Deleting at once, with no wait.** Simpler, but one stolen session could erase someone.
- **Keeping the guest's band when they sign up.** Saves a question, but the account would have no
  month and year, and so no birthday rollover.
