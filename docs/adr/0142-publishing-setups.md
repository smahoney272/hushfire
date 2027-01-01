# 0142. A setup is published as its name and its choices, and nobody is told whose it is

- Status: Accepted
- Date: 2026-12-30

## Context

[community.md section 8](../design/community.md#8-creator-tools) wants a directory of setups anyone can start a game from: those the games come with, and those people publish for everyone.
Someone can already keep a setup, or share it in a space ([ADR 0103](0103-keeping-setups.md)).
It's a name of up to 40 characters, a game, its rule changes and what's changed of its roles and counts.
Decision 6 of the design keeps operator review for packs and scripts offered to everyone.
Under-18s have accounts too, so whatever people publish can be both by them and read by them.

## Decision

- **Anyone with an account can publish a setup, straight away.** All of it but the name is a choice the game itself offers, and the server checks it can be played. The name is checked by the instance's word list, as it would be where under-18s are.
- **Nobody is told who published one,** only that it's their own. There's no description, link or picture.
- **Only games everyone here is offered.** A space's own pack isn't one, since others couldn't play it.
- **The same setup is there once,** whatever it's called, and one that changes nothing isn't published.
- **Someone can have 20 published, and publish 5 in a day.**
- **Signed-in people see them.** Under-18s, and anyone whose age isn't known, aren't shown those of games rated for adults.
- **How complex one is comes from its pack.** It's how many of the roles it draws from are ones the pack says ask more of whoever plays them, given as a number and in words: none, up to a third, or more.
- **Starting from one copies it.** Changing or taking out the published one changes no copy.
- **A report goes to the instance's team.** They can hide it, which they can undo. Whoever published it still sees that one, marked as hidden.
- **Operators can turn publishing off** with `published_setups = false` under `[packs]`. Then nobody is shown other people's.

## Consequences

- One stays when its publisher's account is deleted, with nothing that says whose it was.
- The app is sent up to 500, the last published first, and finds and orders them itself. An instance with more needs searching on the server.
- After a game's pack changes, one that can't be played any more is shown only to whoever published it.
- Hiding one hides that name. The same choices can be published again under another.
- Likes and how often one is played are in [ADR 0143](0143-likes-and-plays.md). Publishing a listing's template is in [ADR 0144](0144-publishing-templates.md).

## Alternatives considered

- **Showing who published it.** Credit is nice to have, but it would show strangers the names of under-18s, and give someone a way to be found.
- **A moderator reading each one first.** There's little in one to read, and small instances have nobody to do it.
- **A description.** It would help people choose, and would need the same care as a listing's words. The choices already say what's different.
