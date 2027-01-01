# 0053. First start

- Status: Accepted
- Date: 2026-12-23

## Context

A new instance used to be open the moment it started, with nobody in its team. People could make accounts
and open rooms, and their reports went to nobody. An operator had to know to run
`hushfire-server team` afterwards.

## Decision

- **An instance is closed until it's set up.** Nobody can open a room or make an account, and every page
  says so. Playing in person on one device needs no server, so it still works.
- **A one-time code from the server's log proves someone runs the server.** The log gets one at each
  start, and every day until the instance is open. Each works for a day, and all of them stop working once
  it's open. `hushfire-server setup-code` prints another, for whoever can't get to the log.
- **At `/setup`, whoever gives a code makes an account or signs in, and becomes an operator.** Wrong codes
  count towards the same limit as wrong sign-in codes.
- **They choose the safety settings before opening:** what the instance file says, or a preset. One that
  loosens the file's settings has to be agreed to, as with any later change
  ([ADR 0029](0029-one-policy-engine.md)). Every change is in the audit log, and so is opening.
- **The sign-in methods and links are shown, not asked for.** They're in the instance file, and the app is
  built with them, so a form couldn't change them. Missing links don't stop it opening.
- **The server still can't add to its team.** A database function adds the operator, only for a code that
  works and only until the instance is open. The server can't take back that it's open.
- **Once open, an instance never closes this way,** so each server stops asking the database.

## Consequences

- An instance that had an operator before this counts as set up, and stays open.
- **One with accounts and no operator closes when it's upgraded,** until someone uses the code. Its rooms
  go on, and people can still sign in. That's intended: nobody there could handle a report.
- An instance without accounts can't have an operator, so it's always open. Turning accounts on later
  closes it until it's set up.
- Whoever can read the server's log before the instance is open can become its operator. They could
  usually reach its database too.
- Someone who takes over the server before it's open could make themself an operator. Afterwards they
  can't, as before.
- The development seeder marks its instance as set up.

## Alternatives considered

- **Making the first account the operator.** Whoever found the address first would run the site.
- **Naming the operator in the instance file.** It needs their address before they have an account, and
  doesn't work for someone who only uses a passkey.
- **Only warning that there's no operator.** The instance would still be open with nobody reading reports.
- **Refusing to open without terms, privacy and rules links.** People trying it out with friends would put in
  anything to get past. The Safety settings page already says what's missing, and `OPS2` will warn more.
