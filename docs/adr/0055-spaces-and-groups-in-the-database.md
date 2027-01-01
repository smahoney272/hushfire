# 0055. Spaces and groups in the database

- Status: Accepted
- Date: 2026-12-24

## Context

[ADR 0017](0017-scope-chain.md) says permissions, settings and moderation follow a chain: instance, then
space, then group. It doesn't say how that's stored, exactly what each role allows, or how far the
instance's own team reaches into a space. The features built on it (`SPC2` onwards) all need one answer.

## Decision

- **One table holds spaces, personal spaces and groups** (`scopes`), so members, roles, settings and later
  games refer to a place in one way. The instance has no row, because it's the tenant
  ([ADR 0027](0027-tenancy.md)).
- **The database keeps the chain in shape.** Its references refuse a group inside a group, a group in a
  personal space, anyone else in a personal space, and someone in a group who isn't in its space.
- **A trigger gives every account its personal space,** however the account is made. It goes when the
  account does.
- **Everyone in a place is a member, and can have several roles too.** What they may do is all of their
  roles' permissions together, so another role never takes anything away:

  | May                         | Member | Narrator | Moderator | Admin | Owner |
  | --------------------------- | ------ | -------- | --------- | ----- | ----- |
  | Take part                   | Yes    | Yes      | Yes       | Yes   | Yes   |
  | Run games                   |        | Yes      |           | Yes   | Yes   |
  | Moderate                    |        |          | Yes       | Yes   | Yes   |
  | Manage members              |        |          |           | Yes   | Yes   |
  | Change settings             |        |          |           | Yes   | Yes   |
  | Add groups                  |        |          |           | Yes   | Yes   |
  | Read its audit log          |        |          |           | Yes   | Yes   |
  | Delete it                   |        |          |           |       | Yes   |
  | Give Moderator and Narrator |        |          |           | Yes   | Yes   |
  | Give Admin and Owner        |        |          |           |       | Yes   |

- **Owners, admins and moderators are 18 or over,** because a space's moderators will read its reports. A
  Narrator or a member can be younger.
- **Any adult can make spaces,** and own up to five unless the instance says otherwise. With none allowed, only
  operators make them.
- **People have a name in each space,** which nobody else there can have, or one that looks like it. Other
  members see that, their roles and an id that means nothing elsewhere: never their account or their age.
- **People get in by a link,** which whoever runs the space can replace or stop. It's kept as it is, not as a
  hash, because they have to be able to see it again.
- **A name the check has any doubt about is refused in a space,** where a room would let it in and show a
  moderator. They can ask for it to be allowed.
- **A role in a space reaches all its groups.** Being only a member doesn't: people join a group itself.
- **A group is open or by link.** Anyone in the space sees an open one and can join it. Only the people in one
  by link know it's there, with whoever has a role in the space, because that role reaches it. Its link works
  only for people in the space, and tells anyone else just that they aren't. Nobody is put in a group: they
  join. People have the same name in a group as in its space. A space has up to 100.
- **The instance's team deals with trouble anywhere, and doesn't run or join a community because of their
  job.** Its moderators can moderate in every space and group. Operators can too, and can read the log and
  delete a place. Auditors can read the log.
- **A space always keeps an owner who isn't banned,** when someone leaves or gives the role up. Deleting an
  account doesn't wait for that, because it's a person's right. If it leaves a space with no owner, an
  operator can name one, and only then.
- **A ban stops taking part from where it was given down,** and stops the roles given there and below. A
  space's admin whom one group bans can still look after that group.
- **A room is in one place:** a space, a group, or the personal space of whoever opened it. A guest has no
  personal space, so their room has no place, and the instance's rules cover it.
- **A room in a space or a group is for its members,** signed in, even with the link. It takes a role that runs
  games to open one. It has the place's audience and rules, which nobody chooses for one room. Nobody can play
  under another member's name. A private room still takes anyone who has its link.
- **Members find a place's rooms on its page** while someone is in them. A locked one shows only to the people
  in it, and a group's shows only on the group's page, so a group by link stays hidden.
- **Leaving or being taken out of a place doesn't stop a game under way.** Back in the lobby, or when they next
  connect to it, they can't stay, as when the instance's rules change.
- **Deleting a place ends its rooms,** and deletes them. A private room outlives its opener's account, because
  other people are in it.
- **A place stores what it asks for, not what results.** The settings in force are worked out from the
  instance down each time, so a stricter instance is stricter everywhere at once
  ([ADR 0029](0029-one-policy-engine.md)). Nobody on the instance's team can loosen a space's own choice
  for it.
- **Code asks about a permission, never a role,** through `Access::may` in `crates/hushfire-server/src/spaces`.

## Consequences

- Custom roles are named sets of the same permissions ([ADR 0061](0061-custom-roles.md)).
- Changes to who's in charge lock the space's row, so they queue behind each other within one space.
- Reading someone's access takes a few small queries. A room should read it when someone comes in, not on
  every action in a game.
- Whether anyone is in a room is known to the server it's open on. Where an instance runs several, each tells the
  others ([ADR 0170](0170-rooms-on-several-servers.md)).
- Trying to make a member a moderator tells an owner if they're under 18, as it does an operator
  ([ADR 0054](0054-the-team-in-the-console.md)).
- Someone taken out can come back while they have a link that works. Keeping someone out is a ban, which
  a moderator gives ([ADR 0057](0057-bans-and-appeals-in-spaces.md)).
- An operator who wants to run someone's space has to be given a role in it like anyone else, which is in
  its log.

## Alternatives considered

- **A table each for spaces and groups.** Every table that belongs to one would need two references, and a
  check that only one is set.
- **Making the personal space in the server's code.** Accounts are made in several places, and one that
  forgot would leave an account without one.
- **Storing the settings in force.** Every change at the instance would have to rewrite every space, and a
  missed one would stay too loose.
- **Letting anyone with the link into a space's room.** It would suit bringing a friend along, but someone
  taken out or banned could come back as a guest. A private room is there for that.
- **Letting operators do anything in a space.** It's simpler, but people would find the instance's staff
  changing their community without having been asked in.
