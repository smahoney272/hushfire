# 0059. Profiles

- Status: Accepted
- Date: 2026-12-24

## Context

[Community.md section 1](../design/community.md#1-accounts-and-profiles) gives an account a name, pronouns and a
picture. [ADR 0055](0055-spaces-and-groups-in-the-database.md) already keeps a name for each space someone is in,
and a room asks for a name on the way in. Moderators need to be able to see the names someone has
had, because changing a name is the easy way to start again after a report. But an
old name can be private, above all for someone who has transitioned.

This is built in two parts. This one is names, pronouns and the pictures the app has. Uploading a picture (`ACC3b`)
is in [ADR 0060](0060-uploaded-photos.md).

## Decision

- **An account has one profile,** and still has a name of its own in each space. The profile is what forms start
  with. Changing it changes nothing anywhere they've already joined.
- **Nobody else is sent a profile.** There's no page about a person yet. People see what's shown where they are: the
  list of a space's members has each one's picture, and their pronouns unless they've chosen that nobody sees them.
- **A room never gets pronouns from a profile by itself.** The form starts with them if everyone may see them, or if
  the room is being opened in a space and the person's spaces may. They can change or empty it. An invite link
  doesn't say it's a space's before someone joins, so there only "everyone" counts.
- **Profiles are always checked by the strict rules** ([ADR 0048](0048-name-and-text-checks.md)), since one profile
  goes with someone into rooms and spaces with minors. A name the check would only flag in a room is refused here
  until a moderator allows it, because nobody has a case to look at it from.
- **There are twelve pictures to choose from, or one made from the name.** They use only the text's colour and quiet
  lines, so none looks like a team or a state in a game. They're decorative: the name is always beside them. Guests
  have the one made from their name.
- **A room copies the picture when someone comes in,** and keeps it until they leave. The server reads it from the
  account; an app can't send one. A guest who signs in to keep their seat keeps the picture they had, so it can't
  tell anyone they signed in.
- **Names someone stops using are kept for a year,** from their profile and their spaces. The profile page says so.
  Only the instance's team can read them, from a case they've claimed, with a reason that goes in the audit log. A
  space's moderators can't, because what someone is called in one space is nobody's business in another. The names
  go with the account when it's deleted, and are in its own download.
- **Taking someone's name takes it from their profile too.** Undoing that lets them use it again, and doesn't put it
  back.

## Consequences

- A name in a space isn't changed when a moderator takes a name, as before. The space's own moderators see to it.
- The copy of an account kept for a child-safety report doesn't have its profile. The room's evidence has the name
  that was used.
- An app that's older than its server shows a picture it doesn't know as the one made from the name.
- Names from before this was built aren't in the history. Nothing has been released, so no real instance has any.

## Alternatives considered

- **A whole profile for each space.** Different pronouns or pictures in each place are more to keep in step than most
  people want. The name is what people asked to vary, and it already does.
- **Letting a space's moderators read past names.** They'd learn what someone is called in other spaces.
- **Keeping no past names.** Then someone reported could change their name and be a stranger to whoever reads the
  next report.
- **Choosing a colour for the picture.** Colours mean teams and states here.
