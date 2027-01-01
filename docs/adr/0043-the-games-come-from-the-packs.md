# 0043. The games come from the packs installed

- Status: Accepted
- Date: 2026-12-21

## Context

Every pack needed Rust of its own: a module listing its files by hand, entries in the games'
catalog, and more lists in the scenario runner and the web app. So adding a role meant a change to
Rust, and two people working on packs changed the same files. The compiler and the game builder were
already generic.

Game ids are the hard part. An instance's `enabled_games`, rooms and saved games all hold them, and
they followed no rule: `werewolf` is a pack's name and `low-tide` a setup's.

## Decision

- **A catalog is built from the packs installed.** Installing a pack's files compiles it and adds
  a game for each of its setups, all or none. Nothing in the code names a pack's files or setups.
- **Every pack installs the same way.** The app's build finds the folders in `content/official` and
  `content/conformance` and puts their files into it. They're installed from those files when first
  needed, as a pack read from a folder or a zip is.
- **A game's id is `<pack>-<setup>`,** such as `werewolf-wise-woman`. The four games released with
  other ids, `werewolf`, `low-tide`, `long-night` and `mistfall`, keep them for good. That list is
  closed, and no other pack can take those ids.
- **Clashes are refused.** A pack can't be installed twice in one catalog, and one whose game would
  take another pack's id is refused whole.
- **Reading is a crate of its own,** `hushfire-packs`, because the crates that compile and play
  packs do no I/O. It reads into memory, never onto disk, and stops at the compiler's size limits
  as it unpacks, so a small zip can't fill the memory. Links are refused.

## Consequences

- A new pack, role or setup in `content/` needs no Rust. A new game needs its scenarios and
  vocabulary, and the generated list of games the web app reads.
- `hushfire-scenario --pack <folder or zip>` plays any pack as it is now, so authors can test
  without a build of the app.
- Renaming a pack or a setup changes its game's id, so it's a new game. Released ones can't be
  renamed.
- The server and the app still offer only the packs built in. Storing other packs and getting
  them, with their text, to the app and an offline board is `PK2`, and installing them on an
  instance is `PK3`.
- One more dependency, `zip` (MIT), with only its deflate support. Neither the board on phones nor
  a released server includes it.

## Alternatives considered

- **Ids written in each setup's file.** Authors could choose them, but two packs could choose the
  same one, and it would change the pack format and every fingerprint.
- **Ids as `<pack>/<setup>`.** It can never clash, but ids are names everywhere they're kept,
  checked and put in addresses, and the released ones would still be exceptions.
- **Compiling the built-in packs during the build.** Nothing to compile on the phone, but the
  compiler would be built twice, for the machine building and the phone, and built-in packs would
  take a path of their own.
