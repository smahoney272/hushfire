# Folk Mafia

The traditional party game of a town trying to vote out the mafia hidden in it, run by a Narrator or by the rules. All names
and wording are original to Hushfire (see `CONTENT_POLICY.md`).

It plays differently from Folk Werewolf by day: the vote is open the whole time, everyone can change their mind until the
day ends, and it takes more than half of the living to put anyone out.

- `pack.yaml`: the teams and the phase plan: a deal, then nights and days until a team wins.
- `roles/`, `setups/`: six roles and two setups. `small-town` has citizens, a doctor, a detective and mobsters, for 5 to 15
  players. `big-city` adds the vigilante, and the drifter,
  who is innocent but looks guilty to the detective, for 7 to 15.
- `rules/`: what a doctor's care does, and where players talk online.
- `i18n/en.ftl`: every word players read.

Scenarios that play the pack are in `crates/hushfire-scenario/games/mafia-big-city/scenarios/`.

## Releases

### 0.1.0

- The first release.
