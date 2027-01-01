# Contributing to Hushfire

Thanks for helping. Hushfire is built in the open by its community. This guide covers how to set
up, how changes flow, and the standards every change meets, whether it was written by a person,
an AI assistant, or both.

## Ground rules

- Follow the [Code of Conduct](CODE_OF_CONDUCT.md).
- Follow the [content and IP policy](CONTENT_POLICY.md). In short: no game content we don't have
  the rights to ship.
- Using AI tools? Read the [AI usage policy](AI_POLICY.md). You are accountable for everything
  you submit.
- Write code to the [coding standards](docs/coding-standards.md). They cover layout, naming,
  errors, docs, logging, tests and commits for Rust and TypeScript, and list what the tools check.
- How decisions are made and who can merge is in [GOVERNANCE.md](GOVERNANCE.md). Questions go
  where [SUPPORT.md](SUPPORT.md) says.
- For anything bigger than a small fix, **open an issue first**. Significant
  technical decisions are recorded as [Architecture Decision Records](docs/adr/).

## Setting up

Prerequisites:

| Tool    | Version                         | Install                                                                       |
| ------- | ------------------------------- | ----------------------------------------------------------------------------- |
| Rust    | pinned in `rust-toolchain.toml` | [rustup](https://rustup.rs/), which picks up the pinned version automatically |
| Node.js | 24 LTS                          | [nodejs.org](https://nodejs.org/)                                             |
| pnpm    | pinned in `package.json`        | `corepack enable` (or `npm install -g pnpm`)                                  |
| Docker  | recent                          | runs Postgres and Valkey for local dev and the server's tests                 |

Tools the checks use. Prebuilt binaries with
[cargo-binstall](https://github.com/cargo-bins/cargo-binstall) take seconds, where `cargo install`
compiles each for minutes:

```sh
cargo binstall cargo-nextest cargo-deny wasm-bindgen-cli@0.2.130   # or: cargo install --locked ...
pipx install "reuse[charset-normalizer]"                             # licensing (REUSE)
pnpm --filter @hushfire/web exec playwright install chromium        # the browser tests
```

```sh
pnpm install   # installs JS tooling and the git hooks (lefthook)
cargo test     # builds and tests the Rust workspace
```

The in-person app runs the rules engine as WebAssembly. Build it before working on the web app, and
again after changing the Rust crates:

```sh
cargo install wasm-bindgen-cli --version 0.2.130 --locked   # once, the version in Cargo.lock
pnpm build:engine
```

The engine's and the web app's tests stop with "The WASM engine isn't built" when it's missing, and
warn "WASM bundle is stale" when the Rust it's built from has changed since, as after switching
branches. `pnpm check` rebuilds it in both cases.

## Running locally

Start Postgres (`db`), Valkey (`valkey`) and `hushfire-server` (`server-dev`) in Docker with persistent storage and
cached Cargo build volumes, run migrations and the development seeder, and launch the Vite web app
natively on `:5173` (proxying API and WebSocket requests to `:8080`):

```sh
pnpm dev
```

Set `HUSHFIRE_DEV_SERVER=native` to run `hushfire-server` natively on the host instead (requires a
full native C/Rust linker).

Useful variants:

- `pnpm dev:db`: start only local Postgres (`127.0.0.1:5432`, with persistent storage in `db-data`),
  Valkey (`127.0.0.1:6379`) and LiveKit (`127.0.0.1:7880`), which carries voice in the online browser tests.
- `pnpm dev:seed`: apply pending migrations and run the idempotent seeder
  (`crates/hushfire-server/src/seed.rs`).
- `pnpm dev:down`: stop local containers while keeping `db-data` and Cargo cache volumes.
- `pnpm dev:reset`: wipe only `db-data`, recreate Postgres, and re-run migrations and seeding.

### What the seeder adds

`crates/hushfire-server/src/seed.rs` writes these, and running it again puts them back as they
were. It's for local development only: never run it on a real instance.

- **Facts about the seed** in `instance_metadata`: the seeder's version (`dev_seed_version`), the
  instance's name (`dev_instance_name`) and its enabled games (`dev_enabled_games`).
- **A development admin account,** adult, in the instance's tenant, with one way in by email:
  - **Email:** `admin@hushfire.localhost`. Signing in by email prints the code and link in the
    server's log, because the example instance sends mail with `[mail] provider = "log"`. Look for
    `email not sent` in the `pnpm dev` output.
  - **Recovery code, its known "password":** `HUSH-FYRE-DEV2-ADMN`. Like every recovery code it
    signs in once, and each run of `pnpm dev:seed` makes it work again.
  - It's the development instance's operator, so it sees reports at `/moderation`.
- **That the instance is set up,** so it's open. To try first start, leave the seeder out: run
  `hushfire-server` on an empty database and look for the code in its log.

Any other address can sign up the same way, with its code in the log.

### Trying a game

`http://localhost:5173/in-person` runs a game from one device. Online rooms are off by default. To
try one, copy `deploy/instance.example.toml` to another file in the repository, set `online` to
`"invite_only"` under `[rooms]`, and start with `HUSHFIRE_CONFIG` naming your copy. Each player
needs their own browser or profile, because a browser remembers who it is in a room. To try one
alone, use the lobby's "Try it alone" section: `pnpm dev` builds the server with the
`simulated-players` feature, which lets a room's Narrator fill the empty seats with simulated
players.

Simulated players can play whole games against a running server with rooms on. Each checks every
message it's sent ([testing.md](docs/design/testing.md#simulated-players)):

```sh
cargo run -p hushfire-sim -- game 127.0.0.1:8080 --players 8 --games 3 --trouble 10
cargo run -p hushfire-sim -- scenario 127.0.0.1:8080 crates/hushfire-scenario/games/werewolf/scenarios/*.yaml
```

The load check plays about a hundred of them against a server of its own for about ten minutes,
and fails if game traffic, database writes, Valkey calls or memory per game are more than 10%
worse than `crates/hushfire-server/tests/load-baseline.json`
([testing.md](docs/design/testing.md#load-tests)). It needs Docker:

```sh
cargo test -p hushfire-server --test load --locked -- --ignored --nocapture
```

A change that makes one worse on purpose writes a new baseline (set `HUSHFIRE_LOAD_BASELINE=write`)
and says why in its pull request.

The nightly runs ([testing.md](docs/design/testing.md#soak-tests-fuzzing-and-chaos)), fuzzing,
chaos and the soak, also run by hand before each release until the project has a machine for them.
The chaos run and the soak need Docker. The soak takes three hours; `HUSHFIRE_SOAK_MINUTES=15`
makes a short one:

```sh
HUSHFIRE_FUZZ_CASES=20000 cargo test -p hushfire-sim --test fuzz --release --locked
HUSHFIRE_FUZZ_CASES=20000 cargo test -p hushfire-server --test fuzz --release --locked
cargo test -p hushfire-server --test chaos --locked -- --ignored --nocapture
HUSHFIRE_SOAK_MINUTES=180 cargo test -p hushfire-server --test soak --locked -- --ignored --nocapture
```

A failure found by fuzzing is kept in the crate's `proptest-regressions/`: commit it with the fix.

See [deploy/README.md](deploy/README.md) and [apps/web/README.md](apps/web/README.md) for server
and web configuration details.

## Making a change

1. Create a branch from `main`.
2. **Write tests with the change.** A bug fix starts with a test that fails without it. Behavior
   in the rules engine needs unit tests, plus property tests where an invariant is involved (see
   below).
3. Keep pull requests small and focused. Several small PRs are easier to review than one large one.
4. Run the checks ([Running the checks](#running-the-checks)): `pnpm check` while you work, and
   `pnpm check --all` before the pull request merges. The pre-push hook runs clippy and the Rust
   tests.

5. If players, pack authors or operators would notice the change, add a line to
   [CHANGELOG.md](CHANGELOG.md) under Unreleased.
6. Open a pull request and complete the checklist in the template.

### Running the checks

`scripts/check.mjs` runs the checks a change needs, with as much at once as is worth it:

```sh
pnpm check           # what your change touches, compared with origin/main
pnpm check --all     # every check CI runs, before a pull request merges
pnpm check --list    # what it would run, without running it
```

`pnpm check` looks at the files changed since `origin/main` (commits, staged, unstaged and new
files). A Rust crate that changed is checked with every crate that depends on it, so a change to
the engine checks everything and a change to the server checks only the server. The web's checks
run when `apps/` or `packages/` change, or a crate the app or server is built from. Formatting and
licensing are always checked. `--all` runs everything, whatever changed; it covers the list in
`AGENTS.md`.

Each check's output is in `target/check/<name>.log`, and failures print the end of theirs. It's
faster than running the commands one by one because:

- **The Cargo builds run one after another,** since they would only wait for each other's lock,
  while Prettier, REUSE, cargo-deny, ESLint, the type check and the offline browser tests run
  beside them.
- **The Rust tests run under cargo-nextest** when it's installed, so the test binaries run at the
  same time instead of one by one. Doc tests run after, because nextest skips them.
- **One Postgres and one Valkey serve the whole run.** The server's tests otherwise start a pair for
  each test binary, or for each test under nextest. The script starts them, names their ports in
  `HUSHFIRE_TEST_POSTGRES_PORT` and `HUSHFIRE_TEST_VALKEY_PORT`, and removes them at the end.
- **The online browser tests reuse the server the Rust tests built,** through
  `HUSHFIRE_E2E_SERVER`, rather than building it again with other features. The generated
  TypeScript is written by programs from that same build.
- **The pre-push hook doesn't repeat a check.** A full run that passes with nothing uncommitted is
  recorded in `hushfire-checked.json` in the shared git directory, by the hash of every file. A
  push of exactly those files passes at once.
- **`pnpm build:engine` builds the board for WebAssembly,** so the separate
  `cargo build --target wasm32-unknown-unknown` isn't needed when it runs.

Two rules keep the checks running at once from making each other fail:

- **The web's tests and the online browser tests wait for Cargo.** They run after the Rust tests,
  one at a time: while Cargo compiles, vitest's workers can take longer to start than the 60
  seconds vitest allows, and beside the Rust tests the online browser tests' waits run out.
- **One run at a time on a machine.** Every worktree's runs share the cores, the dev database and
  the browser tests' ports, so a run holds `hushfire-check.lock` in the shared git directory
  (`git rev-parse --git-common-dir`) and a second run waits, saying whose run it's waiting for. A
  lock whose run has died is taken over. `--list` doesn't take it.

#### Mutation testing

After changing the rules engine, see whether its tests would notice a mistake in the lines you changed
([testing.md](docs/design/testing.md#mutation-testing)):

```sh
cargo binstall cargo-mutants
git diff origin/main > target/change.diff
cargo mutants --in-diff target/change.diff -j 4
```

Each takes about ten seconds. Any it lists as missed got past the engine's own tests; the games' and the modules' may still catch it. The whole engine is `cargo mutants -j 4`, and takes hours. On Windows, run it in
a clone without `node_modules`, whose links it can't copy.

Development builds keep only line numbers for debugging, which more than halves `target/`. To see
variables in a debugger, build with `CARGO_PROFILE_DEV_DEBUG=full`.

Several worktrees each build the workspace from scratch. [sccache](https://github.com/mozilla/sccache)
shares their compiled dependencies: install it (`cargo binstall sccache`) and set
`RUSTC_WRAPPER=sccache` in your environment.

### Testing standards

- **The engine is deterministic and tested heavily.** Properties such as "no event is ever
  visible to a player it shouldn't be", "replaying the event log reproduces the same state" and
  "the same seed gives the same game" are checked with property-based tests (`proptest`), not
  just examples.
- **Hidden-information leaks are bugs with security severity** (see [SECURITY.md](SECURITY.md)).
  Every new kind of event or view needs a test showing who can and can't see it.
- **Integration tests run against real services** (Postgres and Valkey via Testcontainers), not
  mocks of them.
- **End-to-end tests** (Playwright) cover multi-player flows, with several browser contexts
  acting as different players.
- Never delete, skip or weaken a test just to get CI green. Explain in the PR why a test
  changed.

## Commits

- Use [Conventional Commits](https://www.conventionalcommits.org/): `feat(engine): add night
order resolution`, `fix(web): ...`, `docs: ...`. The commit-msg hook and CI check this.
- **Sign off every commit** with `git commit -s`. This adds a `Signed-off-by:` line and
  certifies the [Developer Certificate of Origin](https://developercertificate.org/): you wrote
  the change, or otherwise have the right to submit it under the project's licenses. CI rejects
  pull requests with unsigned commits. If you forget, run `git rebase --signoff main` and
  force-push your branch.
- If an AI tool helped substantially, add a `Co-Authored-By:` trailer naming it. Your own
  sign-off still certifies the change.

## Licensing of contributions

Your contribution is licensed under the license that already applies to the files you change.
[REUSE.toml](REUSE.toml) maps paths to licenses, as summarized in [LICENSE.md](LICENSE.md).
**Code must not move from an AGPL-licensed area into an Apache-licensed area**, such as from the
server into the engine, unless everyone who wrote it agrees.

## Whitelabelling

Hushfire instances can be rebranded, so **never hard-code the product name, logo, colors or
legal text in user-facing code**. Read them from the instance configuration. See
[ADR 0004](docs/adr/0004-whitelabel-instances.md).
