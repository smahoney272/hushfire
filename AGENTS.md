# Hushfire: guide for coding agents

Hushfire is an open-source, system-agnostic platform for social deduction games, played online
or at a real table and run by rules or by a human facilitator. The Rust workspace in `crates/`
holds a pure rules engine that also compiles to WASM, and an axum server. The React + TypeScript
PWA lives in `apps/`. Decisions and the reasons for them are in `docs/adr/`.

## Invariants

Every change upholds these. Each one protects something that is costly or impossible to fix
after release.

1. **Projections, not state.** The server owns game state. A client receives only its
   _projection_: exactly what the rules let that player know. Every event type declares its
   visibility. Every new event or view ships with a test showing who can and who can't see it.
   A leak is a security bug (`SECURITY.md`).
2. **Pure engine.** `hushfire-engine` is a pure function of (game definition, event log, seed):
   no I/O, clock, threads, global state or panics. It builds for `wasm32-unknown-unknown`. Time
   and randomness come in as inputs.
3. **Clean-room content.** Names, ability text, art and lore are original, or are third-party
   content admitted under `CONTENT_POLICY.md`. Implement mechanics generically. When a request
   names a specific commercial game (Blood on the Clocktower, Town of Salem), build the general
   mechanic with original names and wording.
4. **Instance config owns the brand.** User-facing name, logo, theme, copy, legal links and
   enabled games come from instance configuration (ADR 0004). "Hushfire" appears in code
   identifiers, docs and the optional "Powered by Hushfire" attribution.
5. **Accessible by default.** Every screen meets WCAG 2.2 AA plus the AAA criteria in ADR 0005.
   Game state is never conveyed by colour alone, the whole game can be played by keyboard and
   with a screen reader, and motion has a reduced-motion version. UI changes include an
   `axe-core` check.
6. **License direction.** Apache-2.0 paths (engine, schema, stdlib, games, packs, maker, board, scenario, sim, `packages/engine`) depend only on
   permissively licensed code. Code flows from Apache areas into AGPL areas, never the reverse.
   `REUSE.toml` is the map. A new dependency passes `cargo deny check` and is justified in the
   PR.

## Working loop

1. Read the ADRs for the area you're touching. If the change contradicts one, or makes a
   decision of similar weight, propose a new ADR (`docs/adr/README.md`).
2. Start **red**: write the test that fails on the missing behavior or the bug.
3. Make it green with the smallest change, then refactor.
4. **Done means every check is green.** `pnpm check` runs what your change touches while you
   work; `pnpm check --all` runs everything before merge (`CONTRIBUTING.md#running-the-checks`).
   It runs the Cargo builds in turn and the rest beside them, with nextest and one shared Postgres
   and Valkey, and covers this list:

   ```sh
   cargo fmt --all --check
   cargo clippy --workspace --all-targets --locked -- -D warnings
   cargo test --workspace --locked        # or: cargo nextest run --workspace, plus cargo test --doc
   cargo build -p hushfire-board --target wasm32-unknown-unknown --locked   # pnpm build:engine does this
   cargo run -p hushfire-games --features ts --example typescript   # commit what it changes
   cargo run -p hushfire-server --features ts --example protocol-typescript  # this too
   cargo deny check                               # licences, advisories and sources of dependencies
   pipx run --spec "reuse[charset-normalizer]" reuse lint   # every file's licence
   pnpm format:check
   pnpm build:engine                              # the engine as the app runs it, after Rust changes
   pnpm test:same                                 # games come out the same in Rust and WebAssembly
   pnpm lint && pnpm typecheck && pnpm test:web   # when apps/ or packages/ change
   pnpm e2e                                       # Playwright, when screens change
   pnpm dev:db && pnpm e2e:online                 # whole online games, when rooms or their screens change
   ```

   When a check fails, fix the cause. Tests, lints and thresholds stay at least as strict as you
   found them. Change a test only when the behavior it specifies has changed, and say so in the
   PR.

## Coding standards

**Read [`docs/coding-standards.md`](docs/coding-standards.md) before writing code.** It is the
single reference for people and agents: layout, naming, errors, docs, logging, tests,
dependencies and commits, with what the tooling enforces. The essentials:

## Rust conventions

- Files have a soft limit of about 800 lines, tests aside. Split one that passes it, in a commit
  that only moves code.
- Library crates return `thiserror` error enums. `anyhow` belongs only at binary edges.
  Non-test code propagates errors with `?`. Tests may `unwrap`.
- Encode invariants in types: newtype IDs (`PlayerId`, `SeatId`), and enums instead of booleans
  and strings, so illegal states can't be represented.
- Engine invariants (determinism, replay equals live play, visibility) get `proptest`
  properties. Projections get `insta` snapshots.
- Log with `tracing`. Document public items.
- `engine` and `stdlib` use `BTreeMap`/`BTreeSet`, never hash maps, and no clock, threads or I/O.
  Their `clippy.toml` bans these.

## TypeScript conventions (`apps/`)

- Strict TypeScript. Types shared with Rust are generated from the Rust definitions and are the
  single source of truth.
- User-facing strings go through i18n. Branding comes from instance config.
- Feature folders in layers (`eslint.config.mjs`), named exports only, tests beside the
  file, styles from Hearthlight tokens.

## Git

- Conventional Commits (`feat(engine): resolve night order`), one concern per commit and per PR.
- Use `git commit -s` once a human has reviewed the change (DCO sign-off), and add a
  `Co-Authored-By:` trailer naming the AI tool.

## Where to look

- `docs/design/`: the design doc. Start with its overview, `docs/design/README.md`.
- `docs/adr/`: decisions and the reasons for them. Read these before changing architecture.
- `CONTENT_POLICY.md`: read before adding or generating any game content.
- `docs/coding-standards.md`: how code is written here.
- `CONTRIBUTING.md`: setup and testing standards.
- `SECURITY.md`: what counts as a vulnerability here.
