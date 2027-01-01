# 0100. Operators install packs in the console, and spaces add their own

- Status: Accepted
- Date: 2026-12-27

## Context

Packs that aren't built in have somewhere to live and a way to every screen ([ADR 0099](0099-storing-packs.md)), but nothing
installs one. The overview's decision 6 says who may: spaces publish data-only homebrew themselves, and packs with scripts, or
offered to every space, need an operator. [ADR 0003](0003-third-party-content.md) makes operators responsible for what they add,
and promises them licence details, reports and takedowns.

Until now the instance file has set the most an instance can offer, and the console could only narrow it.

## Decision

- **A pack is uploaded as a zip, and checked before anything is kept.** The server compiles it and says every problem, with the file
  and line, as the author's own tool does. Installing sends the same zip again with the fingerprint that was checked, so what's
  installed is what was looked at.
- **An operator installs for the whole instance, in the console.** Uploading it is the review: the screen shows what the pack says
  about itself (its licence, where it came from, its rating and what it contains), and asks them to confirm that they may share it.
- **An installed pack's games are offered at once,** without the instance file naming them. Installing one is a deliberate act by the
  person the file belongs to, and is in the audit log. They can turn a game off like any other. The file still says which of the
  built-in games are offered.
- **The file sets which licences are accepted,** as SPDX identifiers. The default is a list of common ones that allow commercial use,
  as this repository does. A pack whose expression can't be met with them is refused, as is one adapted from work whose licence can't.
- **A new version has to be numbered honestly.** It's checked against the version in use as [ADR 0011](0011-pack-versioning.md) says.
  Going back to an earlier version is allowed.
- **Ratings follow the room's audience.** A pack for adults is offered only in rooms and spaces for adults only.
- **A space's owners and admins, and whoever has a role that lets them, add packs for that space and its groups alone,** up to 10,
  unless the instance file says otherwise. These hold data only. Their words go through the same lists as names: a word that's never allowed stops
  the pack, and one that only has a moderator look at a name doesn't. A pack can't take the name of one the instance has. If the
  instance later installs one with its name, the instance's is played.
- **A space asks for its pack to be offered to everyone,** and that waits in a queue for an operator. Packs with scripts wait
  there too, for a yes that gives them to that space alone. A version it has already is played until then.
- **Taking a pack down is more than removing it.** Its document is deleted at once, and that fingerprint can't be installed again
  here. Games being played hold their own copy of the rules, and no new one starts. A device that hasn't kept the pack's words can't
  word such a game any more: what was taken down for what it says shouldn't still be shown.
- **Anyone can report a pack,** with or without an account, from wherever its game is named. A pack is the same everywhere, so reports go
  to the instance's team. Each keeps the pack's words, because the pack may be gone by the time it's read. If a space added
  the pack, the report is about whoever did, who can be told why it went and appeal.

## Consequences

- An instance can offer games its file doesn't list, so whoever reads the file sees less than the whole. The console lists them all.
- Compiling on the server costs it some work, so only so many run at once, and never on the threads that answer players.
- A pack with a small change is a new fingerprint, so a takedown doesn't stop someone uploading it again altered. Reports do that work.
- A pack's images are kept and shown only when an operator uploads it ([ADR 0109](0109-pack-pictures.md)).

## Alternatives considered

- **Compiling in the app before uploading.** The server would have to check the result as closely as compiling it, and the compiler
  would go to every phone.
- **Keeping the instance file as the limit for installed packs too.** An operator would have to edit a file and restart the server for
  each pack, and spaces could never add any.
- **Keeping uploads that are waiting to be confirmed.** Something would have to clean up after them, and sending a small file twice
  costs little.
