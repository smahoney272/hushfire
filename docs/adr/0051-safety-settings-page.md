# 0051. A public Safety settings page made from the settings

- Status: Accepted
- Date: 2026-12-23

## Context

[ADR 0028](0028-instances-own-safety-rules.md) lets each operator change any safety setting, and in
return has every instance publish a page saying where it departs from Hushfire's defaults. Players and
parents should be able to judge an instance before joining it. The page is only worth having if it can't
be out of date, can't be turned off, and doesn't claim more than is true.

## Decision

- **The server compares the settings in force with the defaults** and answers at `GET /api/safety`,
  whether or not rooms or accounts are on. Nobody writes the page, so nobody can leave anything out. The
  comparison is the one the audit log uses, so both agree on what's looser.
- **It's read from the database each time.** `GET /api/instance` may show what the server last read, but
  a page people judge an instance by can't. If the settings can't be read, the page says so and shows none.
- **Anything that allows something the default doesn't is "looser",** even if it's stricter in another
  way, such as offering different audiences.
- **It says nothing about who changed a setting or when.** That stays in the audit log.
- **Every page links to it, from the footer, and no setting removes the link.**
- **Rules for features that don't exist yet are listed apart,** under a heading that says so. Otherwise
  the page would suggest that direct messages or voice are here. Whatever builds one moves its settings to
  the rules now, in `apps/web/src/safety/words.ts`. None are left, so the page has no such list any more.
- **The page doesn't name Hushfire,** because the instance's own name is what people know
  ([ADR 0004](0004-whitelabel-instances.md)). It says "the software this site runs on" and "recommended".
- **The operator is named by `[identity] operator`,** which is optional. The page lists it with the terms,
  privacy information, community rules and contact, and says which are missing. The server warns about the
  same ones each time it starts.
- **The two fixed protections are stated with the source link beside them,** because someone running
  changed code could remove them, and the AGPL makes them publish it.

## Consequences

- A new setting needs words for each of its choices. The app's types and a test fail until it has them.
- An operator who changes the defaults' meaning in their own fork changes what counts as a departure. The
  source link is the only answer to that.
- When a later version changes a default, instances that follow it show no departure, and those that
  don't do. That's intended: the page compares with the current recommendation.
- The operator's name is in the public configuration, so it's part of what's built into the app, and changing it needs a rebuild, like the rest of the brand. Since [ADR 0172](0172-serving-the-app.md) a restart is enough.
- The safeguarding lead, the response time and a waived checklist joined the page with teens-only spaces
  ([ADR 0062](0062-teens-only-spaces.md)).

## Alternatives considered

- **Listing only the departures.** Shorter, but a parent would have to know the defaults already.
- **Sending finished sentences from the server.** The app already has the translations, and typed
  settings let its build check that none is missing.
- **Refusing to start without a named operator.** It would stop someone running a private instance for
  friends from trying it at all.
