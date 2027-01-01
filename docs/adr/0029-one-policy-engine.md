# 0029. One server-side policy engine, built from typed settings

- Status: Accepted
- Date: 2026-12-18

## Context

Many features ask a safety question: may this person join, take a seat, whisper, send a direct
message, befriend, publish voice, show video, appear in suggestions, see a profile?
[safety.md section 3](../design/safety.md#3-the-policy-engine) says they should all be answered in
one place, because checks written separately drift apart and one missed check is a hole. Today
`safety::Policy` in the server answers one question, joining a room, from the age band and the
room's audience ([ADR 0022](0022-guest-ages-and-room-audiences.md)). This is the second ADR of work
item `SAF1`.

## Decision

- **One policy engine on the server answers every safety question.** Features ask it and never
  decide for themselves. It runs only on the server. Screens are told what's allowed so they can
  hide what isn't, and are never trusted. In-person play on one device doesn't use it.
- **It's a pure function:** an action, the person acting (band, how their age was given, account
  age, roles), the other person if any (band, and whether either blocked the other), the place
  (instance, space, group, room, audience) and a rough country, plus the settings that apply, give
  a decision. The caller gathers the facts; the engine does no I/O and reads no clock. That makes
  every combination testable without a database.
- **A decision is one of three:** allow; refuse, saying which rule and level refused; or allow in a
  safer form, such as a stranger's message going to a request inbox, or a whisper between a minor
  and an adult falling back to text.
- **Refusals carry two kinds of reason.** A public one names the rule and level ("This space doesn't
  allow direct messages"). A private one, for an age or a block, is always shown only as "You can't
  send this." The type makes it impossible to put a band or a block into the public kind.
- **Rules are typed settings, one for each action at each level,** such as `DirectMessages =
Everyone | Members | Friends | Off`, not a rule language. Volunteers can read them, the console
  can show them, and tests can try every value.
- **Each setting type knows which of two values is stricter.** The effective setting for a place is
  the instance's value tightened by the space's, then the group's, so "below the instance, only
  stricter" ([ADR 0028](0028-instances-own-safety-rules.md)) holds by construction, not by checks
  in each feature.
- **The two fixed protections aren't settings.** No setting can allow what a block refuses, and no
  setting reaches the minimum age's floor.
- **A public reason is given only when anybody would hear it.** The rules that don't depend on the
  other person's age or a block are asked first. If strangers can't message anyone here, a blocked
  stranger hears that rule named, like every other stranger. Hearing "You can't send this" instead
  would tell them they're blocked.
- **Changes apply to new actions at once.** Games already running keep their audience until they
  end. Every change to a setting is written to the audit log.
- **It lives in the server crate,** as a module with no I/O, `safety/`, which grew from `safety.rs`. It
  can move to a crate of its own if another program ever needs it.

## Consequences

- Adding a feature with a safety question means adding an action and its setting to the engine,
  with table tests, before the feature can ask.
- Property tests check that no setting turns off a fixed protection, that no space or group setting
  loosens its instance's, and that no refusal's public reason holds a band or a block.
- Screens get a summary of what's allowed for the current place, from the same engine, so the
  buttons they hide match what the server would refuse.
- `SAF3` builds it, starting by moving today's room checks into it unchanged.

## Alternatives considered

- **A policy language such as Cedar** (Apache-2.0, in Rust) **or OPA's Rego.** Very flexible, and
  well tested. But volunteers would have to read and write policies, the console couldn't show them
  as simple choices, and "only stricter below the instance" would need its own analysis rather than
  following from the types.
- **Each feature checking for itself.** Quickest at first, and the drift safety.md warns about.
- **Checking in the browser too, and trusting it.** Fewer round trips, but anyone can change their
  browser.
- **Storing each place's effective permissions.** Faster to read, but stale whenever a setting
  above changes.
