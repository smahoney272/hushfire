# 0175. Stricter settings by country

- Status: Accepted
- Date: 2026-12-31

## Context

[safety.md section 3](../design/safety.md#3-the-policy-engine) counts a rough country among the facts a safety decision is made from, and [ADR 0028](0028-instances-own-safety-rules.md) lets a country only make things stricter. Accounts have had room for a country since the first tables. Nothing filled it in or read it, so an operator whose players' countries ask for more, such as a higher minimum age, could only be stricter with everyone.

This record specifies how a rough country becomes known.

## Decision

### Knowing the country

- **It's looked up once, when an account is made,** from the connection's address, in the place database the operator already names for the list of sessions. We don't ship one. Only the country's two letters are kept, never the address.
- **Its owner can correct or clear it** on their account page. Nobody else is told it, operators and moderators included. The audit log says that someone changed theirs, and not to what.
- **With no database, no match, or no account, there's none,** and the instance's settings hold. A guest has none: looking one up for every guest would mean keeping where they are for a room that lasts an evening.

### Using it

- **Operators choose the countries, and what's stricter in each,** on a page of the console. No country's law is built in, and nothing is stricter until an operator says so. A country can't loosen anything: it uses the same type a space's own settings do.
- **Only settings about a person can be a country's:** the minimum age, who can be in touch with whom, who sees a minor's profile and games, private voice, the wait to talk among strangers, cameras and streaming. Audiences, name rules, photos, links in chat, paid games, protective holds and teens-only staff are about a place that people from everywhere share, so they stay the same for all of them.
- **Between two people, both countries' settings hold.** An adult elsewhere can't do to a child what the child's country rules out. Only the minimum age is left out for the other person, because it's about how old someone is where they are.
- **A refusal never says it was the other person's country.** It reads like one that turned on their age or a block. A rule from someone's own country is named as the instance's.
- **The public safety page lists the countries and what's stricter in each.** Changes go in the audit log with the country they're for, and loosening one needs a yes.

## Consequences

- The policy engine gets each account's country from the same place as its age, so a new feature can't forget it.
- The country is a guess at best. A VPN or a holiday gives the wrong one, and anyone can say they're from somewhere else, just as they can give another age. It's for following a rule in good faith, and isn't a check.
- Someone refused an account because of a wrong guess has no account page to correct it on. They can only try from another connection or ask the operator.
- Accounts made before an operator names a database have no country until their owner gives one.
- Someone whose country's minimum age rises above theirs keeps their account and can't join rooms, as when an instance raises its own.

## Alternatives considered

- **Asking for the country at sign-up.** One more question for everybody, on instances where nothing depends on it.
- **Looking it up at each visit.** It would follow people as they travel, and change what a child may do between one day and the next.
- **Ready-made settings for some countries.** They'd be legal advice, and out of date.
