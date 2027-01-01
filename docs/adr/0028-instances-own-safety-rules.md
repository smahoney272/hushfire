# 0028. Instances own their safety rules, with two fixed protections

- Status: Accepted
- Date: 2026-12-18

## Context

Laws about online safety and minors bind whoever operates a service, and under
[ADR 0004](0004-whitelabel-instances.md) that's each instance operator. Those laws differ by
country and keep changing. [safety.md section 1](../design/safety.md#1-who-owns-the-rules) chooses
who owns the rules, and its next steps ask for this to be recorded as an ADR.
[ADR 0022](0022-guest-ages-and-room-audiences.md) already built the first pieces: a minimum
age that can't be set below 13, and audiences an instance chooses.

## Decision

- **Hushfire ships best-practice defaults, and each instance owns its safety rules.** The operator
  can make any safety setting stricter or looser. The flagship runs the defaults as shipped.
- **Two protections are fixed for everyone:**
  - **No accounts or guests under 13.** Hushfire has no child mode, parental consent or child
    privacy handling, so it can't support them. An instance can raise its minimum age, never lower
    it below 13.
  - **Blocks always work.** A block is a person's own protection, not an operator's policy.
- **Only those two.** We didn't fix the protections for minors as well: they're strict defaults
  that only the operator can loosen, in public.
- **Fixed means there's no setting.** The minimum age's type can't hold a number below 13, and
  blocks have no configuration at all. Someone running modified code can change anything, as the
  AGPL allows. This decision is about what the product offers, and the public Safety settings page
  shows the code's source link beside it.
- **Mechanisms that aren't rules aren't settings either:** the audit log, refusals that never
  reveal someone's age or that they blocked you, and reports never showing more than the reporter
  could see. They're how the system works, not choices an operator makes.
- **Loosening has guard rails.** Only the instance operator can loosen a protection, never a space
  or group. The console says what the change exposes and asks for confirmation, and the change is
  written to the audit log, marked as a loosening.
- **Below the instance, settings only get stricter.** Spaces and groups can tighten what the level
  above set, never loosen it. This differs on purpose from settings in general
  ([ADR 0017](0017-scope-chain.md)), where the level above chooses what may be overridden.
- **Each instance publishes a Safety settings page,** generated from its settings, listing where it
  departs from Hushfire's defaults, its named operator and its safeguarding lead if it has one.
- **Presets are starting points:** "Flagship defaults", "Adults-only community" and "Strict, for
  minors". Country presets can be applied or ignored, and only ever make things stricter.

## Consequences

- Hushfire doesn't encode one country's law. Operators answer for their choices, in public.
- The docs say plainly that a declared age is a speed bump, and that these defaults aren't legal
  advice.
- `SAF4` stores safety settings in the database, typed and audited, seeded from the file. The file
  is followed until someone changes a setting in the app, and after that has no say. `SAF12`
  builds the public page. Both need the audit log (`SAF5`) for loosenings.
- A property test checks that no setting turns off either fixed protection
  ([ADR 0029](0029-one-policy-engine.md)).

## Alternatives considered

- **A larger fixed baseline,** such as fixing that adults can't message minors one-to-one. Safer by
  default everywhere, but it puts one view of the law in code, and blocks operators whose own laws
  or communities need something different. The defaults already do this, and loosening them is
  public.
- **Everything configurable, including the minimum age.** It would let an instance accept
  under-13s with none of the protections the law expects for them.
- **Hushfire fixing all the rules centrally.** One rulebook, but the project isn't the provider in
  law, and can't keep up with every country.
- **Letting spaces loosen safety within what the instance allows.** Consistent with other settings,
  but the person who loosens a protection should be the person the law holds responsible.
