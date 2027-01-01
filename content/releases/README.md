# Pack releases

The last released version of each pack in `content/`, compiled to canonical JSON, one file per
release: `<pack>/<version>.json`. The `releases` test in `crates/hushfire-games` checks each pack
the catalog offers against its newest record, as
[ADR 0011](../../docs/adr/0011-pack-versioning.md) asks:

- A pack that still has its released version number may change only what a patch release does:
  text, art and details.
- Anything bigger needs a new version number first, one that says how much changed. Removing or
  changing how a role plays is major, adding roles or setups is minor. Before 1.0.0 the minor
  number acts as the major one and the patch number as the minor one.

When a pack is released, give it its new number and record it:

```sh
cargo run -p hushfire-games --example record_releases
```

Records are never edited or deleted. A change to the canonical format that old records can't be
read in needs a migration for them, as it would for packs stored on servers.
