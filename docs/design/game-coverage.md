# Game coverage plan

Hushfire's engine should run any social deduction game as a content pack, not an engine release.
This note lists the game families we design for, in priority order, and the mechanics unique to
each, so the engine's building blocks cover all of them **from the start**, even though the test
packs land one at a time.

Each family gets an **original** conformance pack: our own roles, names and wording, exercising
the same mechanics (see [CONTENT_POLICY.md](../../CONTENT_POLICY.md)). Only folk games ship as
playable content in this repository.

## Priority order

| #   | Family                                | Reference games                             | Status                    | Why this priority                                                      |
| --- | ------------------------------------- | ------------------------------------------- | ------------------------- | ---------------------------------------------------------------------- |
| 1   | Elimination basics                    | Mafia, Werewolf (folk)                      | Ships as official content | Baseline, fully automated                                              |
| 2   | Narrator-led                          | Blood on the Clocktower                     | Built: `fenlight`         | Core audience, hardest Narrator mechanics                              |
| 3   | Automated priority resolution         | Town of Salem                               | Built: `gaslight-row`     | Hardest fully automated resolution                                     |
| 4   | Secret government                     | Secret Hitler (CC BY-NC-SA, so not in repo) | Built: `guild-hall`       | Decks, tracks and elections: proves the engine handles more than roles |
| 5   | Team missions                         | The Resistance, Avalon                      | Built: `salt-road`        | Proposal and secret-contribution loop                                  |
| 6   | One night / role swap                 | One Night Ultimate Werewolf                 | Built: `borrowed-coats`   | No elimination, uncertain own role                                     |
| 7   | Split rooms                           | Two Rooms and a Boom                        | Built: `parted-decks`     | Stresses channels and breakout rooms                                   |
| 8   | Secret word, questioning              | Spyfall, The Chameleon                      | Built: `wrong-postcard`   | Interrupt votes, timed rounds                                          |
| 9   | Restricted clue-giver                 | Werewords, Insider                          | Built: `locked-box`       | Limited response vocabulary                                            |
| 10  | Bluff and challenge                   | Coup                                        | Built: `velvet-court`     | Claims, response windows                                               |
| 11  | Restricted communication              | Deception: Murder in Hong Kong              | Built: `silent-supper`    | A role that can't talk freely                                          |
| 12  | Traitor in a cooperative game (light) | Feed the Kraken, Dark Moon                  | Built: `winter-station`   | Hidden contributions, conversion                                       |
| 13  | Secret swaps                          | Mascarade                                   | Built: `moonlit-ball`     | Pretend actions, counter-claims                                        |
| 14  | Traitor in a cooperative game (heavy) | Battlestar Galactica                        | Later                     | Two-stage loyalty, heavy board state                                   |
| —   | Real-time action                      | Among Us                                    | Out of scope              | Only its emergency-meeting loop is covered                             |

## Unique mechanics by family

1. **Elimination basics:** day-start or night-start; vote to eliminate (plurality, majority,
   no-elimination option); a team night kill agreed in team chat; alignment investigation;
   protection; optional role reveal on death; moderator narration.
2. **Narrator-led:**
   - a Narrator's board with markers;
   - setup modification (roles that change the role pool);
   - different night order on the first night than on later nights;
   - ability malfunction with Narrator-chosen false information;
   - players registering as another role or alignment;
   - pressure to claim a role;
   - nominations limited per nominator and nominee each day, with sequential hand-raise voting;
   - one-time votes for dead players;
   - mid-game joiners and removal votes;
   - pairwise special-case rules;
   - Narrator-checked game-end conditions.
3. **Automated priority resolution:**
   - simultaneous night actions resolved by priority;
   - attack and defense levels;
   - recorded visits (who visited whom);
   - roleblock and redirect, with immunities;
   - a private night conversation between two players;
   - faction chats;
   - dead chat, plus a role that bridges dead and living;
   - last will and death note shown on death;
   - whispers that everyone can see happening but not read;
   - a trial phase (defense, then a guilty, innocent or abstain judgment);
   - neutral roles with unique win conditions;
   - conversion.
4. **Secret government:**
   - a rotating leader seat;
   - a nominated partner, with eligibility limits;
   - a simultaneous hidden vote revealed all at once;
   - a failed-election tracker that forces an outcome;
   - a hidden deck: draw, discard, pass to the partner, enact;
   - tracks that unlock powers at thresholds that depend on player count;
   - a special election that breaks the rotation;
   - investigating a player's party (not their role);
   - execution;
   - veto, unlocked by a track;
   - victory by track, or by electing a specific role late in the game;
   - knowledge rules that depend on player count.
5. **Team missions:** leader rotation; team size by round and player count; a public
   approve/reject vote; a loss after N rejections; secret mission contributions where only the
   totals are revealed; missions that need two fails; a final guess by one role that can
   reverse the result; a passed-along investigation token.
6. **One night / role swap:** a single night with a fixed wake order; swaps between players and
   with **unowned center slots**; a player's final role may differ from their starting role and
   be unknown to them; no elimination before one simultaneous vote; the winner is decided by
   final roles.
7. **Split rooms:** two rooms with separate channels; a leader per room (elected, and able to be
   usurped); simultaneous hostage exchange each round; consensual card or color sharing between
   two players; round timers that shrink; victory based on which roles end up in the same room.
8. **Secret word, questioning:** a secret dealt to everyone except the spy; a structured
   question-and-answer turn order; an accusation that **interrupts** play to call a vote;
   the spy can stop the clock to guess; scoring across rounds.
9. **Restricted clue-giver:** one player answers only with a fixed set of tokens (yes, no,
   maybe and so on) from a limited supply; a guess timer; a vote after the guess to find the
   hidden role.
10. **Bluff and challenge:** public role claims that aren't verified; a **response window**
    after each action (challenge or block) that can chain; losing a challenge reveals a hidden
    card; resource counters; several hidden cards per player; exchanges with the deck.
11. **Restricted communication:** a role that communicates only by placing markers on clue
    tiles; a secret choice by the culprit; one accusation per investigator; a final guess by
    another role.
12. **Traitor in a cooperative game (light):** hidden contributions shuffled together and
    revealed as a group; a mid-game team change (conversion); investigations as group actions;
    loyalty dealt later.
13. **Secret swaps:** pass-or-swap where the swap can be faked; role claims with counter-claims;
    periodic checks that reveal cards.
14. **Traitor in a cooperative game (heavy):** loyalty dealt in two stages (a sleeper phase);
    skill checks with hidden contributions; revealing yourself unlocks new actions.
15. **Meetings (Among Us):** an emergency vote with a discussion timer, a skip option and
    optional confirmation of the ejected player's role.

## Building blocks these imply

The engine needs these from day one, even where the first official games don't use them:

- **Seats and slots:** player seats, plus unowned slots (center cards, a deck's top).
- **Hidden state with a per-viewer view:** roles, cards and tokens, each with its own rules for
  who knows what.
- **Phases with configurable automation:** timers, on-expiry actions, warnings and Narrator
  hand-off at every step.
- **Votes:** simultaneous or sequential, public or secret, plurality, majority or threshold, with
  abstain or skip, weighted or one-time votes, and votes that can interrupt play
  ([voting.md](voting.md)).
- **Structured proposals:** a leader proposes, others approve or reject, and a tracker counts
  failures.
- **Secret contributions with an aggregate reveal.**
- **Decks, hands, discards and tracks with thresholds that unlock powers.**
- **Rotating and special seats** (leader, president), with eligibility rules.
- **Action resolution:** simultaneous with priority, sequential wake order, or a response window
  with chains.
- **Registration and malfunction layers** between an action and its result (misinformation).
- **Rooms and channels driven by game state** (public, team, private pair, dead, observers), with
  restricted vocabularies.
- **Team changes and win conditions** evaluated per player, per team or per final role.
- **Multi-round scoring.**

## How we prove Narrator-led and automated-priority games

Coverage is measured by **ability patterns**, not by characters. Each pattern gets its own
conformance test, using original roles that recombine patterns rather than mirroring any one
character. Each listed hard interaction gets a dedicated interaction test.
**Coverage claim:** every pattern and every listed hard interaction has a passing test.
[pattern-coverage.md](pattern-coverage.md) names the test for each.
