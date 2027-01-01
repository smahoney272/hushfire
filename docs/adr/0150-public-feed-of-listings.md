# 0150. A public feed of listed games, for the spaces that choose it

- Status: Accepted
- Date: 2026-12-30

## Context

[instances.md section 11](../design/instances.md#11-linking-instances-later) keeps one thing possible: an instance's listed games can be offered as a feed, so that a directory of many instances could gather
them one day without full federation.

[The directory](0113-public-listings.md) is only for people with an account, because without one we don't know someone's age or whom they've blocked. A feed gives that up. Anyone can read it, including
people nobody would let into a game, and what's been read can't be taken back.

## Decision

- **It's off until the operator turns it on,** with `[rooms] feed = true`, which needs `online = "public"`.
- **Then each space chooses for itself,** and none is in it until someone who can change its settings says so. A space that lets people with an account see its games hasn't said that everyone else can. Stopping
  listing games undoes the choice.
- **Whoever lists a game there is told** before they do, on the form.
- **It's `GET /api/feed`, as JSON,** with a version, the instance's name and address, and up to 500 online games that haven't started, the soonest first.
- **For each game it says** its id and page, title, game, space, audience, start, length, seats and how many are free, whether it has a Narrator, how people talk, who it suits, its language and whether it costs
  something. Joining needs an account, as before.
- **It names nobody.** Whoever runs the game isn't in it, nor their thanks, the description, the group, the price or anyone with a seat.
- **It leaves out:**
  - every game of a teens-only space ([ADR 0149](0149-teens-only-listings.md)), and any game run by someone under 18, even where they can list one;
  - games in person, since it would tell everyone where strangers will be and when;
  - games that take only people who were invited.
- **What's in it is decided by the directory's own check,** as for someone nobody knows anything about. A game that's hidden, taken down or run by someone who no longer could goes from both.
- **It can be a minute old.** The server keeps its answer that long, so that asking often costs little. That's why it has no limit for each connection.
- **Any site's page can read it,** since it's the same for everyone.

## Consequences

- Another site can show an adults-only game to anyone. The feed says who each game is for, and whoever shows it has to keep to that. Its page here still asks for an account and an age.
- A title is whatever its writer put there. It passes the name filter, and someone who puts their own name in one is putting it in the feed.
- Taking a game down takes it out of the feed within a minute, and not out of anything that copied it. The app says so.
- New fields can be added to version 1. Taking one out or changing what it means needs a version 2.

## Alternatives considered

- **The operator's choice alone.** It's simpler, and it would publish the names of spaces that had only agreed to be seen by people with an account.
- **A calendar or RSS.** Both are easy to subscribe to, and neither has anywhere to say who a game is for.
- **Asking for a key.** It would say who's reading, and an operator would have keys to hand out. What's in the feed is meant to be harmless to anyone.
- **ActivityPub.** It's for following people and answering them, and nothing here is a person.
