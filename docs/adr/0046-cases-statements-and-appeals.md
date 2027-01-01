# 0046. Cases, statements of reasons and appeals

- Status: Accepted
- Date: 2026-12-23

## Context

[safety.md section 5](../design/safety.md#5-moderation) asks for queues, triage, actions, statements
of reasons and appeals. Most people play as guests, with no account or address, and they have to be
told what was done to them and be able to appeal too. Many of the team play here themselves, so a
moderator can be in the game a report came from. There are no spaces yet, so everything belongs to
the instance.

## Decision

- **A case is its first report.** Later reports about the same person in the same game join it while
  it's open, and it's as urgent as its most urgent report. There's no second record to keep in step.
- **Who was there is kept with each report,** as the accounts in the room at the time, and anyone who
  signs in to a place in that room later. They're never shown its case, or told there is one, even
  after they leave or the room is gone. The same goes for whoever made it and whoever it's about.
- **Being out of a room is worked out from the actions,** and never stored beside them. A ban and a
  removal can overlap, and lifting one mustn't undo the other.
- **Nobody's number in a room is used again,** because a guest is known only by it.
- **An action's id is its link.** It's random, so only the person told has it. The link shows the
  statement and takes the appeal, with or without an account. A report's id works the same way, to
  show what was decided.
- **A statement never says who reported or who decided,** only that a person did.
- **A ban is one rule in the policy engine**
  ([ADR 0029](0029-one-policy-engine.md)). It refuses every question that
  involves anyone else. A banned account can still sign in, to see why, appeal, and take or delete
  its data.
- **Someone else decides an appeal, if there's anyone else to.** A team of one decides its own, and
  the statement says so.
- **The team is changed by a command, `hushfire-server team`,** run as the owner of the tables. The
  server's own login can only read the team, so taking over the server doesn't make anyone a
  moderator. Only an operator can act on someone in the team.
  [ADR 0054](0054-the-team-in-the-console.md) changes this for moderators.
- **Closed cases are deleted after a year,** by a database function that refuses any sooner, unless
  they're on hold or an appeal is waiting.

## Consequences

- Whoever is sent someone else's link can read that decision. It names nobody.
- Being removed or banned doesn't stop someone coming back signed out, under a new name. Locking the
  room does.
- A moderator who plays as a guest isn't known to be in the game. The guide asks them to sign in.
- An action reaches rooms open on the server it was taken on at once. A room open on another server
  hears of it when it's next opened, until rooms are shared between servers.
- Mutes and removing content join the list of actions with the work that brings them, as forced
  renames have ([ADR 0048](0048-name-and-text-checks.md)).
  Queues for spaces and the move up after 72 hours came with [ADR 0056](0056-queues-for-spaces-and-groups.md).
  Bans from spaces and the second appeal came with [ADR 0057](0057-bans-and-appeals-in-spaces.md).

## Alternatives considered

- **A table of cases.** It would hold one report's worth of facts twice.
- **A secret made for each link.** The ids are already random and unguessable.
- **Adding moderators from the app.** It needs the server to be able to change its own team. The
  operator console (`OPS1`) can revisit it.
