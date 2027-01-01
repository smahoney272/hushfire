# 0049. Protections for minors, and a hold on child-safety reports

- Status: Accepted
- Date: 2026-12-23

## Context

[safety.md section 7](../design/safety.md#7-minors) lists what protects someone under 18, and
section 5 adds a protective hold: an adult reported for child safety can't contact minors while the
report is reviewed. The policy engine ([ADR 0029](0029-one-policy-engine.md)) already decided
messages, friend requests, suggestions, profiles and private voice. It had nothing for links,
streaming or game history, and nothing placed a hold. Messages, friends, streaming and profiles don't
exist yet, so most of these rules have to be ready before anything asks them.

## Decision

- **Links, streaming and game history are questions for the policy engine,** each with a setting
  that's off by default. In chat minors can read, a link that isn't on the instance's list is plain
  text, whoever wrote it. Minors can't send links in direct messages. A game with a minor seated can't
  be broadcast. A minor's game history is private, and if an operator opens it, it's never seen by
  more people than their profile.
- **There's no rule about location, because nothing shows one.** An account's rough country is only
  in its owner's own data.
- **A child-safety report about an adult's account holds it at once.** The hold is placed in the
  transaction that keeps the report, so no way of reporting can miss it.
- **A hold beats every setting.** It stops direct messages and friend requests to anyone under 18,
  even where the operator allows them, and even from a moderator. Everything else goes on as before.
  The refusal gives no reason, because the reason would be the other person's age.
- **A case places one hold.** It ends when the case closes, when a moderator ends it early, or when an
  appeal succeeds. More reports in the same case don't bring it back, so a moderator's decision
  stands.
- **Being held isn't a decision about someone.** Their statement says nobody has read the report yet,
  and reporters aren't told that something was done because of a hold.
- **An operator can turn holds off** (`protective_hold`), and that counts as loosening.
- **The teens-only checklist is left to `SAF14`,** with spaces. Teens only is a rating for spaces and
  their moderators, and the checklist's lead and response time are shown on a page that doesn't exist
  yet. Until then nobody can turn teens only on, which is the strictest it can be.
  [ADR 0062](0062-teens-only-spaces.md) builds it.

## Consequences

- An adult can tell that a report was made, and may guess by whom, because the statement comes
  straight after. The alternative is holding someone without telling them, which the EU's DSA doesn't
  allow and section 5 rules out. The statement never says who, and blocks keep the two apart.
- False reports can hold an adult until a moderator looks, within 24 hours by the target. It costs
  them little, since they can still play.
- Nobody is emailed about a hold. It's on their account page, with a notice count.
- Someone streaming who's refused can work out that a minor is seated, since that's the rule. The
  screen should say only that this game can't be broadcast.
- Guests aren't held. They have no messages or friends.
- Whatever adds messages, friends, chat, streaming or game history asks the engine, and builds the
  person asking with `account::person`, which looks up bans and holds.

## Alternatives considered

- **Banning, or pausing the account.** Safer if the report is true, but one false report would then
  take someone out of their game.
- **Letting a moderator place each hold.** Nobody would be held by mistake, but the hours before
  anyone looks are when it's needed.
- **Holding on every urgent report.** Threats and intimate images aren't about contact with minors, and
  the hold would do nothing for them.
- **Building the checklist now.** It would have been settings with nothing to turn on, and nowhere to
  show them.
