# 0060. Uploaded photos

- Status: Accepted
- Date: 2026-12-24

## Context

[ADR 0059](0059-profiles.md) gave profiles built-in pictures. People also want to use a photo of their own. Hosting
other people's pictures is the riskiest thing Hushfire does so far: a photo can be illegal to have, can show someone
who never agreed to it, and can carry the place it was taken.

We support them for accounts that are 18 or over, on every instance unless its operator turns them
off. This record says how, and what that leaves operators to deal with.

## Decision

### Who has one, and who sees it

- **Only accounts that are 18 or over can upload one.** Everyone else has the built-in pictures. Guests do too.
- **Only people who are 18 or over are told of one,** wherever they are. Anyone younger, in the same room or space, is
  sent the picture they'd see if there were no photo, and nothing says there is one. The policy engine decides
  ([ADR 0029](0029-one-policy-engine.md)). An age is what someone said it was, so this keeps photos from minors no
  better than the age screen does.
- **The operator has a setting, `photos`:** `everywhere`, `adults-only-places` (rooms and spaces for adults only) or
  `off`. It's `everywhere` unless the operator chooses, and `adults-only-places` in the preset that's strict for
  minors. Turning it off stops every photo being served at once, and people can still remove theirs.
- **A seat keeps the photo someone came in with,** as it does the picture. A new one is for the next room. Removing a
  photo takes it out of every room, because someone who wants it gone shouldn't wait for a game to end.

### What's kept

- **Only a small copy that the server makes.** It opens a JPEG, PNG or WebP of up to 10 MB and 12,000 pixels a side,
  turns it the right way up, cuts a square from the middle and writes a new JPEG of 256 pixels a side. The file and
  everything else in it, such as the place and the camera, is never stored. Whatever was hidden in the file is lost
  with it.
- **In Postgres, beside the profile.** A copy is about 10 to 30 KB, so backups, tenancy and deletion work as for
  everything else, with no second store to run. A photo that's on no profile and in no room is deleted.
- **The address of a photo has an id nobody can guess,** given only to those who may see it. The server can't ask who's
  fetching it, since a guest in a room has no session. Browsers keep it for five minutes.
- **The app makes a photo smaller first** only if the server couldn't take it: too large, or a kind that only the
  browser can open.

### When something's wrong

- **People can report a photo** from a room, as they report anyone there, or from a space's list of members. The
  second kind goes to the instance's team wherever it was seen, because a photo is the same everywhere.
- **A report keeps its own copy,** which its owner can't change or delete, for as long as the report is kept. From a
  room, that's only if the reporter could see it.
- **Whoever handles the case opens the photo by choice.** The page doesn't fetch it until then, and each time is
  logged. It's in the file made for the authorities too.
- **The instance's team can take it down.** That deletes the reported photo from the profile and every room, and
  refuses the same photo from anyone afterwards. If the person has changed it since, the new one stays. They're told
  why and can appeal. Undoing it lets the photo be uploaded again, and doesn't put it back.

## Consequences

- **This changes [safety.md section 7](../design/safety.md#7-minors),** which limited pictures to built-in ones in any
  space that minors can join. They're now limited for each person who looks.
- **Refusing the same photo stops only the same photo.** Cropping it, or saving it again, makes another one. There's no
  matching against lists of known abuse images. Those lists are only given to organisations that apply, so an operator
  who wants that has to arrange it, and Hushfire has nowhere to plug it in yet.
- **Nobody looks at a photo before others see it.** An instance relies on reports. The
  [risk-assessment template](../operators/risk-assessment.md) and the
  [child-safety guide](../operators/child-safety.md) say so, and say how to turn photos off.
- **Hushfire can now hold child abuse material,** in a photo or in a report's copy. The guide says what to do. The copy
  can't be deleted by hand, because it's evidence, and US law requires what's reported to be kept for a year.
- An image library now reads files from strangers. It's Rust, with only three formats on, limits on size and memory, and
  two photos at a time.
- Someone can keep a copy of a photo they've seen, as they can of anything on a screen.

## Alternatives considered

- **Built-in pictures only,** as the research advised. The safest. The owner weighed that and chose uploads for adults.
- **Off unless the operator turns it on.** Fewer instances would take on the risk without thinking about it. The owner
  chose on, so the operator guides say it plainly.
- **No photos in any place that minors can join.** Simpler, but most rooms are mixed, so adults would hardly ever see
  them.
- **Approving each photo first.** Safer, but volunteer teams would have to look at every photo, and most would wait days.
- **An object store.** Another service to run, secure and back up, for copies this small.
- **Making the small copy only in the browser.** Then the server would have to trust that the file is what it says.
