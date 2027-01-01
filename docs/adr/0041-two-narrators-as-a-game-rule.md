# 0041. Two Narrators as a game rule

- Status: Accepted
- Date: 2026-12-20
- Amended: 2026-12-21 (how a seat chooses, and the Narrators' labels, settled by the first pull request)

## Context

This covers the two-Narrator rule: two Narrators with fixed truth roles, one who always gives true
answers and one who always gives false ones. Players choose whom to ask, and the two may swap roles
once. The scope is in
[dead-at-night-and-two-narrators.md](../design/dead-at-night-and-two-narrators.md).

This isn't co-Narrators. Co-Narrators (`RUN2`,
[engine.md section 7](../design/engine.md#7-disconnects-pauses-and-handover)) are several people
with the full view running one game. They aren't built, and they're a large item. Two Narrators
with truth roles change how information reaches every player, which makes them a game modifier
([game-model.md section 7](../design/game-model.md#7-special-cases)): a rule of the game, listed
on the setup screen with its rules text.

Most of what the rule needs exists. Information results have a "must be false" decision type, and
a malfunctioning ability's result is replaced by the Narrator, or by a policy without one
([game-model.md section 5](../design/game-model.md#5-information-decisions)). Setups list the
rules they show ([ADR 0031](0031-setups-add-to-the-plan.md)).

The owner took the scope's recommendations on 2026-12-20: build it as a rule one Narrator runs,
each seat chooses whom to ask each night in public, and the swap is a setting, secret by default.

## Decision

**Two Narrators are a game rule that one Narrator runs.** The app makes the lying Narrator's
answers false. Two people can share the rule only once co-Narrators exist.

- **Each seat chooses a Narrator each night,** before it wakes, in public, as at a real table,
  where a player walks to the person they ask. The choice is a public fact on the seat. A seat
  that doesn't choose keeps its last choice, and the rule's setting gives the first night's.
- **Every information result the seat gets that night** comes from the Narrator it chose.
- **The lying Narrator's answers are false.** A seat that chose the lying Narrator has its
  information results replaced through the malfunction path, with a cause of its own, so the
  Narrator picks among false answers ("must be false"), or a policy does in a game without one.
  A false answer has the same prompt and the same release point as a true one, so nothing about
  its form or timing tells it apart.
- **Answers the Narrator gives aloud,** such as statements by day, are recorded with the
  Narrator's tools (E7), as today.
- **The swap,** once a game, is the Narrator's command. A setting on the rule,
  `swap: secret | announced`, says what the table learns:
  - `secret`, the default: only the Narrator knows. The Narrators' labels are neutral from the
    start ("Narrator 1" and "Narrator 2"), and the table is told once, as the game starts, which
    one tells the truth. A swap then changes nothing anyone else can see. It's a fact only the
    Narrator sees.
  - `announced`: everyone is told "The Narrators have swapped", and the labels ("Truthful" and
    "Lying") swap.
- **The table shows the rule** in words, not by colour alone: each Narrator's label, and each
  seat's choice.
- **Two people, later.** Once co-Narrators exist, each Narrator can be a person, and a seat's
  questions go to the one it chose. That's a pull request of its own after `RUN2`. It's built: see [ADR 0184](0184-two-people-as-the-two-narrators.md).

- **How a seat chooses (amended 2026-12-21).** The rule is a standard module, `narrators`, that
  a game puts in the phases where seats may choose, at least the first one with information in
  it. Each seat is offered "Which Narrator do you ask?" throughout those phases and can change its
  answer; the Narrator answers for a seat at a real table. Neither a night step nor a day action
  was needed: a choice any seat may change at any time is a module prompt, and the night reads the
  choice as it stands when the seat's ability tells it something.
- **How the lie is told (amended 2026-12-21).** The module keeps a `lied-to` fact, seen only by
  the Narrator, on every seat that asks the lying Narrator, and the ability language makes what
  such a seat's abilities `tell` false through the malfunction path. Only what it learns is false;
  the rest of its abilities work ([ADR 0007](0007-ability-language.md), amended).
- **The labels (amended 2026-12-21).** The Narrators keep the names "Narrator 1" and "Narrator 2"
  with both settings, so a seat's choice names the same person after a swap. When the table knows
  which one tells the truth, the screens say so beside the name, in words. That tells the table
  what "Truthful" and "Lying" labels would.

## Consequences

- E12 needs no co-Narrators and no new kind of information decision. It reuses malfunction,
  Narrator choices, and setups' rules.
- It works in automated games too, with a policy giving the lying Narrator's false answers.
- One person voices both Narrators until co-Narrators exist, which is less theatrical at a real
  table.
- A choice that every seat makes each night is new: the night order wakes roles, not every seat.
  The first pull request settles whether it's a game-held ability the night runs for every seat,
  or a day action every seat is offered.
- Visibility tests cover the choice, the false answers, and a secret swap seen from every seat.
- Fenlight tests the rule on its third setup, as a rule like _Long Night_'s Tidemark.

## Alternatives considered

- **Two people now,** each with the Narrator's powers. It's the full experience, but it waits on
  co-Narrators, a large item, for a mechanic no script needs yet.
- **Record only:** the Narrator keeps track with notes and answers by hand. Nothing to build, but
  nothing checks that the liar lied, and nothing reaches the reveal.
- **Choosing once, at the start.** The least to build, but no decision after the first night, and
  so little to deduce.
- **Only answers given aloud go through the chosen Narrator.** That's closest to "asking"
  someone, but those answers are already the Narrator's own and recorded by hand, so the app
  would add little.
- **An announced swap by default.** Everyone knows where they stand, but players just switch whom
  they ask, so the swap changes little.
