# 0022. Guests' ages and room audiences

- Status: Accepted
- Date: 2026-12-17

## Context

Online rooms opened to guests before anyone was asked their age, so an operator had to choose to
turn them on ([ADR 0021](0021-online-rooms.md)). [safety.md section 2](../design/safety.md#2-ages-and-audiences)
designs the answer: four age bands, a neutral age screen, and an audience for every room, with each
instance owning the rules (section 1). Building it meant deciding what's stored, where the checks
run, what happens when the rules change, and what becomes of rooms opened before.

## Decision

- **The month and year go no further than the request.** A guest gives them in the same request
  that opens or joins a room. The server works out the band (13–15, 16–17 or 18+) and keeps only
  that and how the age was given, `declared`, on the person's row. The types that carry a month
  and year have no `Debug`, so they can't be logged by accident. In the month of the birthday it
  counts as still to come, which takes nobody to be older than they are.
- **The instance's rules are typed settings.** `[safety] minimum_age` is 13, 16 or 18: only bands
  are known, and nothing lower than 13 can be written. `[safety] audiences` lists what rooms may be
  for, mixed and adults only by default. Teens only is refused until the safeguarding checklist
  exists ([ADR 0062](0062-teens-only-spaces.md) has it, for spaces only). `[rooms] audience` is what a new guest room is for, mixed by default. The rules are in
  the public configuration, ready for the Safety settings page.
- **A room's audience is chosen when it opens, and never changes.** Changing it would send people
  out of the room, and everyone would see who.
- **One check, on every way in.** `safety::Policy` checks the band against the instance's minimum
  age and the room's audience when a room is opened, when someone joins by its invite link, and on
  every connection in the lobby, which is how anyone rejoins or reconnects. A game under way keeps
  its audience until it ends (section 3).
- **Refusals name no age.** Under the instance's minimum, including under 13, is `refused`. Outside
  the room's audience is `audience`. A connection that's turned away hears only `refused`, and
  nobody else in the room hears anything. No band is ever sent to anyone.
- **The device remembers a refusal, as a speed bump.** After `refused` it can't try again for a day,
  in the room or any other. After `audience` it can't try that room again. Neither keeps the age.
- **Rooms opened before are deleted** by the migration that adds the bands. Their people were
  never asked, and couldn't be let back in.

## Consequences

- Guests can use online rooms. Rooms stay off by default: reports, moderation and the audit log
  aren't built yet, and an operator decides whether to open rooms to strangers.
- A guest's band doesn't roll over on a birthday, since the month and year aren't kept. A room
  lasts at most a year, and the band can only be younger than the truth, never older.
- Whoever opens a room is checked like everyone else, so only an adult can open one for adults.
- Ages are declared. EU guidance doesn't treat that as robust, and a device's wait ends if its
  storage is cleared. Stronger checks add a value to `age_given` without changing the data.
- Loosening a rule is an edit to the instance file, so only the operator can do it. Recording it
  in the audit log waits for the console and the log (section 8).

## Alternatives considered

- **Working out the band in the browser.** Fewer round trips, but the server can't trust it.
- **Keeping the month and year, so bands roll over.** What safety.md describes for accounts. For a
  guest whose room lasts weeks, it's personal data kept for almost nothing.
- **Letting the Narrator change the audience in the lobby.** Flexible, but it would show the
  ages of whoever had to leave.
- **Any minimum age.** An instance could pick 14, but only bands are known, so it couldn't be
  checked.
- **Keeping old rooms, with their people's ages unknown.** It would make a person with no band a
  state the code has to handle forever, for rooms meant only for trying out.
