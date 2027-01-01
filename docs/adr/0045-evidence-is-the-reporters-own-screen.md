# 0045. A report's evidence is the reporter's own screen

- Status: Accepted
- Date: 2026-12-23

## Context

[safety.md section 4](../design/safety.md#4-reports) asks for evidence that can't be changed and
never holds more than the reporter could see. Evidence from a live game is full of secrets, and it's
read by moderators, some of whom play too. A mistake here would leak hidden game state to people the
game's own visibility tests never look at.

There's no text chat yet, so the first evidence is of the game and the people in it.

## Decision

- **The server takes the evidence, not the browser.** A browser could send anything and call it
  evidence.
- **It's what the reporter's screen would be sent if it connected again:** the lobby, or the people
  and the view and story of the game. The code that builds a screen builds the evidence, so whatever
  keeps a secret off the reporter's screen keeps it out of the report. A Narrator sees everything,
  so their report holds everything.
- **In a room that relays an in-person game,** it comes from the server's copy of what that phone was
  sent ([ADR 0037](0037-in-person-relay-and-backup.md)).
- **Names are copied in** as they were then, for the reporter and the person reported.
- **A report made in a room goes over the room's connection,** which already proves who's asking.
  Only that connection is answered. Nobody else is sent anything, so timing gives nothing away
  either.
- **The web form is separate,** for anyone outside a room. It takes a category, words, a place and a
  way to reply, and needs no account.
- **Until there are moderation screens** (`SAF7`), the operator reads reports with
  `hushfire-server reports`. Showing one with its evidence is logged in the audit log.

## Consequences

- Evidence can't leak more than a screen does, and one test holds the two equal.
- Whoever can see a message will be able to report it: chat's evidence comes the same way, when
  there's chat (`TXT1`).
- Evidence has a `version`, because old reports keep the shape they were made with.
- A report outlives its room. The screens that say when a room is deleted say so.
- The operator's command can show the secrets of a game that's still being played, as the reporter
  saw them. The guide says not to read one from a game you're in. `SAF7` enforces it.

## Alternatives considered

- **A picture or copy from the reporter's browser.** Easy to forge.
- **The full game record, cut down when a moderator reads it.** One mistake in cutting it down leaks
  everything. A moderator who needs the full record will ask for it, with a reason that's logged.
- **Reports over HTTP with the room's key.** Someone in a room through their account has no key, so
  it would need a second way to prove who they are.
