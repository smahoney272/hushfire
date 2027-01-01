# 0050. Limits on what one connection can do

- Status: Accepted
- Date: 2026-12-23

## Context

Anyone who can reach an instance could open rooms, join them and make accounts without end. Each
costs database space, and a flood of accounts gets around bans and blocks. Signing in, the report form
and asking for a name to be reviewed were already limited per connection in Valkey
([ADR 0026](0026-accounts-and-sign-in.md)).

An address is a poor stand-in for a person. A club, a school or a convention can put a hundred people
behind one, and one person can move between several. [community.md section
5](../design/community.md#5-trust-and-reputation) also wants limits on new accounts.

## Decision

- **Each connection has a limit on opening rooms (30 an hour), joining them (300 an hour) and making
  accounts (50 a day).** Those are far above what a full venue needs. They stop a script, not a
  determined person.
- **Operators can change them** under `[limits]`, and can't set one to zero. A venue that runs
  conventions needs more, and only its operator knows that. The limits on signing in stay fixed,
  because raising them weakens accounts.
- **The windows are fixed,** and start with the first thing counted. The count is one number in
  Valkey that runs out by itself, under a hash of the address.
- **Joining is counted before the room is looked up,** so guessing at rooms is limited too, and the
  refusal is the same whether or not a room exists. Opening is counted last, so a name that has to be
  changed uses nothing up.
- **Making an account with a passkey is checked at the start as well as the end.** Otherwise a device
  could be left holding a passkey for an account that was never made.
- **If Valkey can't be reached, the answer is no,** like everything else that needs it.
- **An account can make 30 reports in rooms in a day,** besides 10 an hour from one person in one room.
  These are counted in Postgres, from the reports themselves.
- **The server warns in its log** when a connection reaches a limit, without its address, and once
  when a proxy's header arrives that it hasn't been told to read.
- **How old an account is now reaches the policy engine** through `account::person`. That's what
  limits on new accounts are decided by. The only one so far is the wait for voice in public games.

## Consequences

- Behind a proxy, `[server] client_address` has to be set. Without it everyone shares one connection's
  limits, and a busy instance would refuse people.
- When a venue does reach a limit, nobody there can open or join a room for up to an hour. People
  already in a room aren't affected, and can reconnect.
- Guests aren't limited as people, only by connection, because nothing ties one visit to the next.
- Connecting to a room, and restoring one from its backup, have no limit of their own. The secrets they
  check are random and at least 128 bits long, so guessing is hopeless. A proxy is still the place to stop a
  flood of requests of every kind.
- The limits on new accounts that depend on later features come with them: public listings and join
  requests with the directory and joining, and messages with text chat. Each takes a place in
  `limits::Limited`, or asks the policy engine.

## Alternatives considered

- **Leaving it to the proxy.** Every operator would have to get it right, and a proxy can't tell a
  refused name from an opened room.
- **A sliding window or token bucket.** Smoother, but someone can at worst do twice the limit across
  the edge of a fixed window, which doesn't matter at these sizes.
- **Lower limits with a CAPTCHA past them.** It keeps out people using assistive technology, and
  sends visitors to a third party.
- **Letting requests through when Valkey is down.** Taking Valkey down would then turn the limits off.
