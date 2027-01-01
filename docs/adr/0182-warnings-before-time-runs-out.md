# 0182. Warnings before time runs out

- Status: Accepted
- Date: 2026-12-31

## Context

A timer that's about to end is announced to screen readers at a minute and at ten seconds, and everyone else has to be looking at it. [engine.md section 5](../design/engine.md) asks for sound and vibration too, and for long deadlines, which can last up to 30 days, to be shown in each player's own time zone with reminders.

## Decision

- **A device beeps and buzzes** once with a minute left and twice with ten seconds left, in online games. A setting on the device chooses both, either or neither. Both is the default, because someone who's looking away is who it's for.
- **Not at a real table,** where many phones would do it at once and the Narrator's board shows the time.
- **It goes only by the timer that everyone sees,** never by what one player is asked. So a sound heard from someone's device says nothing about them.
- **A timer with an hour or more left** shows how long that is in words, such as "2 days, 3 hours", and the day and time it ends by the device's own time zone. Screen readers are also told when a day and an hour are left.
- **A reminder is a calendar file** that a player saves, which reminds them an hour before. It names the instance and nothing about the game, and has no link into the room, because calendars are often shared.

## Consequences

- A browser may refuse to play a sound until someone has pressed something on the page. The buzz and the screen are still there. iPhones can't buzz from a web page.
- If a timer is made longer, a saved reminder is wrong until it's saved again. The page says so.
- A sound is heard by whoever is near, and by others in a voice call without headphones. It's short and quiet, and can be turned off.

## Alternatives considered

- **Reminders by email or Discord.** The server would have to know about each player's timers when nobody is in the room, and guests have no address. The calendar does it for everyone.
- **Notifications from the browser.** They need a push service run by the browser's maker, which would learn when people play.
- **Off by default.** Few people would find it, and those it helps most least of all.
