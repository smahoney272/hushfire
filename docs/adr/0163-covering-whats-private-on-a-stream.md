# 0163. Covering what's private on a stream

- Status: Accepted
- Date: 2026-12-31

## Context

Someone who streams their screen shows their role, their private chat and their invite links to everyone who watches, some of whom may be playing. [table.md section 9](../design/table.md#9-streaming) has a streamer-safe mode that hides invite codes, messages, account details and pop-ups, and blurs private screens.

## Decision

- **It's a setting on each device,** off to begin with: "When other people can see this screen".
- **What's private is taken off the page, not blurred.** Blurred words can sometimes be worked out, and a screen reader would still read them aloud on the stream. A button shows each thing when it's asked for.
- **What a player alone can see is covered again** each time the day or night changes.
- **The cover is always there,** whether or not there's anything under it. The screen doesn't open what the game asks by itself either, since that would tell viewers who's awake.
- **It covers** a player's role, prompts and notes, the Narrator's whole board, every chat but those everyone reads, where someone is talking, invite links, and the pages about someone's account, messages, friends, news and reports. A link can be copied without being shown.
- **Nothing private is read aloud,** even while it's uncovered.

## Consequences

- We can't cover the browser's address bar, which holds a room's link, or private talk in voice. The setting says so.
- Someone who forgets to turn it on is not covered. We can't tell when a screen is being streamed.
- A Narrator's board on a device at a real table isn't covered. The table display is made to be seen by everyone.

## Alternatives considered

- **Blurring,** as the design had it. See above.
- **Covering only while there's something private.** Then the cover itself would give it away.
