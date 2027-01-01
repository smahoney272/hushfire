# 0176. Statement words and transparency counts

- Status: Accepted
- Date: 2026-12-31

## Context

[safety.md section 5](../design/safety.md#statements-of-reasons) wants templates for statements of reasons that can be edited, and counts for a transparency report. The app already offers moderators usual words for each rule, which they can start from and change. An operator couldn't put their own in their place. Nothing kept counts, and closed cases are deleted after a year.

## Decision

### Words to start from

- **The app's own words stay,** one set for each rule, translated like all other text.
- **An operator can put their own in their place,** for a rule or for one kind of action under it. The closest one is offered: for the action and the rule, then for the rule, then the app's own.
- **They're for one language,** the one the operator is using the site in. A moderator using another gets the app's own words, never a language they didn't choose.
- **They're only a start.** The moderator still presses a button to use them and can change them, and what's sent is what they wrote. Each change is in the audit log with its words.
- **Anyone signed in may read them.** Moderators of a space need them as much as the instance's team does, and they're what people are told anyway.

### Counts

- **A month is counted once, after it has ended,** by the job that deletes old cases and before it deletes any. The counts are then kept for good: reports closed by category and whether something was done, actions by kind and rule and whether an automatic check took them, appeals and how they went, cases reported to the authorities, and how long it took to close half of the reports. Months are in UTC.
- **They hold nobody.** No row says who, where or which case.
- **Only operators see them,** in the console, with a file for a spreadsheet. We don't publish them or lay out a report: what a law asks for differs, and a small instance's numbers can point to someone. The page says so.
- **Everything is counted in the month it was decided in, and the current month isn't shown.** The team's queues hide a case about someone from that person. A live count of reports would tell an operator there's one about them.

## Consequences

- An operator could still work out, after it was closed, that a report they can't see existed. By then whoever it was about has been told if anything was done.
- Months before this was built are counted from the cases still kept, so a first count can go back a year.
- What a Narrator does in their own room isn't counted, because nobody is sent a statement for it.

## Alternatives considered

- **Adding to a count as each thing happens.** Every place that decides something would have to remember to, and a missed one would never show.
- **Templates of a space's own.** Its moderators can change the words each time. Nothing here stops adding them later.
- **Publishing the counts on a page.** It's the operator's decision what to publish, and a page would publish small numbers by default.
