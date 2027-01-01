# 0061. Custom roles

- Status: Accepted
- Date: 2026-12-24

## Context

[ADR 0055](0055-spaces-and-groups-in-the-database.md) gives a space four roles: owner, admin, moderator and Narrator.
Clubs divide the work in other ways. One wants someone who greets new people and does nothing else. Another wants a
deputy who does nearly everything. [Community.md section 2](../design/community.md#2-spaces-groups-and-roles) promised
roles built from the same permissions, and a space's own names for any role.

The danger in letting people build roles is that someone ends up able to do more than whoever gave it to them, or that a
child ends up reading reports of abuse.

## Decision

- **A space makes its own roles, and its groups use them.** Each has a name and any of six permissions: run games,
  moderate, manage members, change settings, add groups, and read the log. It's given in the space, where it reaches
  every group, or in one group, where it counts only there. A space has up to 20.
- **Two things always take a built-in role:** deleting a place, and choosing who has which role. So a role somebody made
  can never be used to pass itself on.
- **Only a space's owners make, change, delete and name roles.** An owner can already do everything a role can, so none
  gives more than its maker has. An admin can't, because by changing a role they have they'd give themselves more.
- **An owner gives any role. An admin gives those that do no more than a moderator and a Narrator do between them,** as
  they already give those two. Nobody can take out someone whose roles they couldn't take away.
- **Anything but running games takes an adult.** [ADR 0055](0055-spaces-and-groups-in-the-database.md) says so for
  owners, admins and moderators. The other permissions read what was done about people, or decide who's among them. A
  role that someone under 18 has can't be changed to do more until it's taken from them. That tells an owner
  that someone there is under 18, as trying to give them the role does.
- **A role with no permissions is a label,** such as "Regular". It shows beside someone's name and opens nothing. Above
  all, it doesn't show them the groups that only their own members know about, which any other role in a space does.
- **A space can call the four built-in roles something else,** on its own pages and its groups'. What they do stays the
  same. The name goes back to the app's when it's emptied, so it's in each reader's language again.
- **Names of roles are checked as a space's name is,** and no two in a space look the same. One that sounds like the
  instance's team is refused, and a moderator can allow it.
- **Making, changing, naming and deleting a role are all in the space's log,** with what it could do before and after.
- **Code still asks about a permission and never a role** ([ADR 0055](0055-spaces-and-groups-in-the-database.md)), so
  nothing built on spaces had to change but the search for who moderates one.

## Consequences

- "Trainee moderator" is refused until a moderator of the instance allows it, because "moderator" is a word for its team.
- A role's name in a space doesn't change what the person running a game is called in its rooms. That's still the
  instance's word.
- The log and the operators' pages call the built-in roles what the app does.
- A role can let someone learn to run games, beside someone who may ([ADR 0181](0181-looking-after-a-space.md)).
- Everyone in a space can see what each of its roles lets people do.

## Alternatives considered

- **Letting admins make roles that do no more than they can.** Changing a role changes it for everyone who has it, so
  every change would have to be checked against each of them. Few spaces need it.
- **Roles for each group.** More to understand, and the same few would be made again in each. A group can use its space's.
- **Making the built-in roles editable too.** Then nothing would be sure about any space, such as that an owner can
  always put things right.
- **Letting a role give other roles.** It needs a ranking of roles to be safe, and people get those wrong.
