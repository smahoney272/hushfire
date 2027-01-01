# @hushfire/engine

What screens receive from the engine, as TypeScript. The design is in
[screen-format.md](../../docs/design/screen-format.md).

- `@hushfire/engine`: the types of every message, view and prompt, and the format's version.
- `@hushfire/engine/board`: a game run on this device, by the rules engine in WebAssembly. Build it
  first with `pnpm build:engine`, which writes `pkg/` and a fingerprint of the Rust it was built
  from. Tests compare that with the Rust as it is now (`freshness.mjs`) and say when to build again.
- `@hushfire/engine/samples`: everyone's view at moments through a whole game of Folk Werewolf, and
  the messages one player's screen sends and receives. Build and test screens against these.

Everything in `src/generated/` is written from the Rust types. After changing what screens receive,
run this from the repository's root and commit the result. CI fails if it's out of date.

```sh
cargo run -p hushfire-games --features ts --example typescript
```

`pnpm test:same` plays every game in the catalog at random in Rust, does the same again in the
WebAssembly in `pkg/`, and checks that every screen, every message to a phone and the saved game are the same
to the letter.

Wording for the keys in a view is in `crates/hushfire-stdlib/i18n/` and each pack's `i18n/`. The
pack's comes first.
