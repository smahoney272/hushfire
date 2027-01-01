# 0114. Saved searches stay private, and a calendar link is a secret

- Status: Accepted
- Date: 2026-12-29

## Context

People look for the same kind of game each week. [community.md section 3](../design/community.md#3-the-directory) wants searches they can save, alerts for
new games, and a calendar they can subscribe to. What someone looks for can say something about them: that they use a screen reader, or play with
adults only. A calendar app can't sign in, so whatever it's given has to be enough by itself.

## Decision

- **An account can save 10 searches,** each with a name. Only its owner sees one. It's in the account's download, and goes with the account.
- **Nothing is saved unless they ask.** A search they only make is used to answer them and forgotten.
- **"New" is what's been listed since they last looked at that search,** counted when they open the directory, up to 50. Their own listings aren't
  counted. Nothing is counted in the background, so nothing records what someone was told.
- **Alerts elsewhere wait for `COM6`,** which gives every kind of notification its channels, quiet hours and settings at once.
- **A calendar link is a random 256-bit secret in an address.** The database keeps only its hash, so it's shown once. Each search has one at most.
  Making another stops the last, and it can be stopped or deleted with its search.
- **The link shows what its owner would be shown at that moment,** by the same rules as the directory. If they're banned from a space or someone blocks
  them, those games go. It has the search's name and nothing else about them, and at most 200 games.
- **"Today" is by the clock they had when they saved it.** The server keeps how far ahead of UTC that was, and not where they are.

## Consequences

- Whoever has a link sees games their owner can, without an account. The page says so where the link is made.
- An address can end up in a proxy's log. Our own logs and traces have no addresses unless an operator turns on debugging.
- A calendar app asks as often as it likes, and most ask every few hours, so a calendar can be behind.
- Once the clocks change, a day in a saved search starts an hour early or late.

## Alternatives considered

- **Keeping searches on the device.** They'd stay entirely private, but a calendar link needs the server to know what to look for.
- **The search itself in the link.** Nothing would be saved, but the address would say what they want, and couldn't be stopped.
- **One link for each account.** Someone who wants two calendars, or to stop one, would need more than that.
