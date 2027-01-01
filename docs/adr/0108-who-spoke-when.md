# 0108. A report says who spoke when, from the reporter's own app

- Status: Accepted
- Date: 2026-12-28

## Context

Voice is never recorded ([ADR 0014](0014-seats-and-retention.md)). [safety.md section 6](../design/safety.md#6-voice-and-video) wants a report about voice to
come with a log of who spoke when, so a moderator can tell whether someone was talking at the time, and over whom. The design had the room keep that log for
30 days, as it keeps its text.

Our server doesn't know who's talking. LiveKit tells the apps, and only about people each can hear.

## Decision

- **Each app remembers whom it heard talking in the last ten minutes,** in memory, and sends that with a report about someone. It goes nowhere otherwise, so no
  log is kept of a room nobody reports.
- **The reporter is told that it goes with the report.**
- **The server keeps what could be so.** It remembers for ten minutes whom each person could hear, also in memory, and drops the rest of what the app says. So nobody can
  claim to have heard a private talk they weren't in, or someone who was muted.
- **It's kept with the report,** as long as the report is, and says which of it was private. The moderator is told whose app it came from, and that the app could have left something out.
- **Where a setup has the Narrator read private talk, they can listen in side rooms too.** They're heard by nobody while they do. Everyone was told before the
  game, as they are for writing. They can't go into a room with someone they may not talk to aloud in private, such as a minor, because that would silence it.

## Consequences

- Nothing about who talked is stored for the games that go well, which is nearly all of them.
- A changed app can claim that someone who could have been talking was. What the moderator sees is one person's account, like the words they write.
- Reloading the page forgets what was heard, and restarting the server forgets who could hear whom. A report made just after has less in it.
- The apps of those in a side room are asked to let the Narrator listen, so a changed app could tell when the Narrator is there.

## Alternatives considered

- **Each app telling the server when its own person talks.** The person reported would be the one saying so, and a changed app would say nothing. It'd also have
  the server collect everyone's talking all game.
- **A hidden listener at the voice server.** It'd know for sure. It would have to receive everyone's sound, private talk included, and we say nobody does.
- **Keeping the log for 30 days.** Someone could report a day later and still have it. It'd be a record of when everyone talked and to whom, for
  the sake of a few reports.
