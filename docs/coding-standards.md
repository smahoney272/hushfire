# Coding standards

How code in Hushfire is written, for contributors. These rules describe what the
code already does, so following them keeps new work consistent with old. Where a rule is
enforced by a tool, the [last section](#what-the-tools-enforce) says which one.

The invariants in [AGENTS.md](../AGENTS.md#invariants) (projections, pure engine, clean-room
content, instance branding, accessibility, licence direction) come first. The bar for tests is in
[docs/design/testing.md](design/testing.md). How to set up and send a change is in
[CONTRIBUTING.md](../CONTRIBUTING.md).

## General

- **Fit in.** Match the file you're in, then the crate or package, then this page. If you think a
  convention is wrong, change it everywhere in its own pull request, not in passing.
- **Stay in your lane.** Shared formats (engine types, pack schema, module interface, screen format)
  change only in their own pull request.
- **Plain words.** Names, docs, comments, errors and UI copy use short, plain sentences in British
  English spelling as the existing text does ("colour", "behaviour"). Game terms are our own,
  never a commercial game's ([CONTENT_POLICY.md](../CONTENT_POLICY.md)).
- **No dead code or stubs.** No commented-out code, no `todo!()` or `TODO` without an issue link,
  no unused exports kept "for later".
- **Files stay small enough to hold in your head.** About 800 lines of code is the most, not
  counting tests, and it's a soft limit: a longer file is fine when it's one thing that reads worse
  in pieces, such as the list of every step in the ability language. When a change takes a file past
  it, split the file by what its parts do, first and in a commit that only moves code.
- **Share the second copy.** Before writing a small helper, look for one. When a second place needs
  it, move it somewhere both can use, such as `hushfire-stdlib`'s `data.rs`, instead of copying it.
- **Formatting is not a matter of taste.** `rustfmt` and Prettier decide. Lines are at most 100
  characters, prose in Markdown included.

## Rust

### Layout

- One crate per concern under `crates/`, named `hushfire-<concern>`. Every crate inherits the
  workspace package fields and `[lints] workspace = true`.
- `lib.rs` starts with a `//!` doc that says what the crate is for and how its pieces fit, then
  declares modules. Keep logic out of `lib.rs` beyond small glue.
- One module per idea, in a single file (`event.rs`), or a folder with `mod.rs` once it needs
  submodules. Unit tests sit at the bottom of the file in `#[cfg(test)] mod tests`, or in a
  `tests.rs` beside it once they're long. Tests of the public API go in `tests/`.
- A type with many methods can have an `impl` block in each submodule, one for each thing it does
  (`day/vote/` nominates in `nominations.rs` and counts in `closing.rs`). The type stays in
  `mod.rs`, and what the submodules share is `pub(super)`.
- Use `pub` for the crate's API and `pub(crate)` for everything else. `unreachable_pub` warns when
  they disagree.
- Imports go in three groups separated by a blank line: `std`, external crates, then `crate::`.
  Import types by name. Call functions through their module (`db::migrate`) when the name alone
  would be unclear.

### Naming and types

- Follow the [Rust API guidelines](https://rust-lang.github.io/api-guidelines/naming.html):
  `UpperCamelCase` types, `snake_case` everything else, `SCREAMING_SNAKE_CASE` constants.
- Every identifier is a newtype (`SeatId`, `PhaseId`, `BatchIndex`), so one can't be passed where
  another is expected. Strings that come from packs are validated on construction and when
  deserialized (`Name`). A name fixed in code is written with `name!("night-order")`, which is
  checked when the crate compiles, so `const NIGHT: PhaseId = PhaseId(name!("night"));` needs no
  error handling.
- Use an enum instead of a `bool` parameter or a string tag. Make illegal states unrepresentable
  rather than checking for them later.
- Derive `Debug` on every type (`missing_debug_implementations` warns), and `Clone`, `PartialEq`,
  `Eq` and `Hash` where they make sense. Put derives in the order the existing code uses:
  `Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize`.
- Engine and pack formats serialize enums and fields in `kebab-case`. Follow the format of the file
  you're changing elsewhere.

### Errors and panics

- Library crates return a `thiserror` enum per module or concern, named `<Thing>Error`
  (`LogError`, `PlanError`). Each variant has a doc comment and an `#[error("...")]` message.
- Error messages are lower case, have no full stop at the end and say what went wrong in plain
  words: `"a name can't be empty"`. Wrap with `#[from]` or `#[error(transparent)]` instead of
  turning an error into a string.
- `anyhow` is only for binaries (`main.rs`). Non-test code propagates with `?`.
- No `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!` or indexing that can go out of bounds
  outside tests. Use `get`, pattern matching, `checked_*` or `saturating_*` arithmetic on values
  that come from input, and return an error instead.
- A lock that might be poisoned is recovered with `unwrap_or_else(PoisonError::into_inner)`.
- `unsafe` is forbidden in the workspace.

### The pure crates

`hushfire-engine`, `hushfire-stdlib` and `hushfire-games` run on the server and, as WebAssembly, on
a phone, where `hushfire-board` runs them for the in-person app. They are pure functions of (game definition, log, seed):

- No I/O, clock, environment, threads or global mutable state. Time and randomness arrive as
  inputs; randomness comes only from the authority's `Seed`.
- Use `BTreeMap` and `BTreeSet`, never `HashMap` or `HashSet`: iteration order must be the same
  on every machine. `hushfire-schema` follows the same rule so its output is canonical.
- Depend on as little as possible, with `default-features = false`, and only on permissively
  licensed crates (invariant 6).

### Docs and comments

- Every public item has a doc comment (`missing_docs` warns). The first line says what it is or
  does, in a sentence. Link related items with intra-doc links and the ADR that explains a rule.
- A public function that returns `Result` has an `# Errors` section, and one that can panic has a
  `# Panics` section (it shouldn't).
- Comments say _why_, not what. Mark a deliberate exception to a lint with
  `#[expect(clippy::lint, reason = "...")]`, which fails once the exception is no longer needed.
  Use `#[allow(..., reason = "...")]` only where `expect` can't work, such as test helpers.

### Logging

- Log with `tracing`, never `println!`. Messages are short, lower case and describe the event
  (`"connection joined room"`). Put data in fields: `tracing::debug!(%room, skipped, "...")`.
- Levels: `error` for a failure someone must act on, `warn` for a degraded state, `info` for
  lifecycle (start, stop, migrations), `debug` for per-connection or per-request detail.
- Never log free text, names, account details or anything a projection would hide. A log line
  must not leak what a player can't see.

### Server

- Configuration is typed and validated on load, with every problem in the error. Secrets come from
  the environment, never the config file.
- Handlers stay thin: they parse, call into a module and map the error to a response.
- Integration tests run against real services in containers (Testcontainers), not mocks.
- **Migrations only go forwards.** Each is a new numbered file in `migrations/`. One that's been
  merged is never edited, renumbered or removed, because databases have already run it: a fix is
  the next migration. If two branches take the same number, the second to merge takes the next.
- **Every table belongs to a tenant.** Its keys and references include `tenant`, and its row-level
  security policy and its grants are in the migration that creates it
  ([ADR 0027](adr/0027-tenancy.md)). Queries run in the tenant's transaction (`db::begin`) and
  bind their values, never building SQL from input.

## TypeScript and React

### Layout

- `apps/web/src/` is split by feature (`home/`, `table/`, `settings/`), each holding its screens,
  hooks, logic and CSS. Shared components live in `packages/ui` and are exported from its
  `index.ts`.
- Features are in layers, listed in `eslint.config.mjs`, and a feature imports only from those
  before its own, so none import each other in a circle. What several features need, such as a hook,
  goes in `shared/`, which imports from none of them. Types generated from Rust can be imported
  from anywhere.
- One component to a file, unless the others are small parts only it uses, or steps of one flow.
- File names: `PascalCase.tsx` for a component, `useThing.ts` for a hook, `camelCase.ts` for
  everything else, `thing.css` for a feature's styles. Tests sit beside the file as
  `*.test.ts(x)`; Playwright tests live in `e2e/`.
- Named exports only. Default exports are for tool config files that require them.

### Code

- Strict TypeScript, as `tsconfig.base.json` sets it. No `any` and no non-null `!` in app code.
  Validate data at the boundary (as `instance/schema.ts` does) and narrow with type guards. Keep
  `as` casts to that validation code, `as const` and CSS custom properties.
- Types shared with Rust are generated from Rust and never edited by hand.
- Function components and hooks only. Props get an exported `<Component>Props` type when the
  component is shared. Prefer union types and discriminated unions to boolean props.
- Every exported function, component and type has a `/** ... */` doc comment, written like the
  Rust ones.
- No `console` in app code. Errors are shown to the person through the UI and announced to screen
  readers.

### Text, branding and style

- Lists, numbers, dates and times are written as the language does: `useList` and `clockIn` in `shared/formats.ts`,
  `useWhen`, or `Intl`. A number put in a message is formatted for you.
- Styles use `inline-start` and `inline-end`, never left and right, so screens turn round for languages written right to left. A drawing
  that's the same either way says so beside its `left`.
- Every user-facing string goes through i18n (`t("table.title")`). Keys are nested by feature and
  type-checked against `locales/en.json`.
- The instance name, logo, theme and links come from instance config. ESLint rejects the literal
  "Hushfire" in app source.
- Colours, spacing and type come from the Hearthlight tokens' custom properties, never literal
  values in components. Shared component classes use the `hf-` prefix with BEM
  (`hf-button--primary`, `hf-button__icon`).
- Every state has a shape and words as well as a colour. Every animation has a reduced-motion
  version. Everything works by keyboard and with a screen reader (ADR 0005).

## Tests

- **Write the failing test first.** A bug fix starts with a test that fails without it.
- **Name a test by the behaviour it checks,** as a sentence: `names_reject_anything_that_could_hold_free_text`,
  `it("keeps a danger button's icon out of its name")`. Not `test_name_2`.
- **One behaviour per test,** arranged as setup, action, assertions. Helpers go at the bottom of
  the test module, or in `src/test/` and `testing.ts` for TypeScript.
- **Pick the right kind:**
  - unit tests beside the code, for logic and edge cases;
  - `proptest` properties for engine promises (determinism, replay equals live play, visibility);
  - `insta` snapshots for projections and other large outputs, with snapshots committed and
    reviewed like code;
  - scenario files for game rules ([testing a pack](pack-authors/scenarios.md));
  - Testcontainers for the server against Postgres;
  - Testing Library with an `axe-core` check for every component and screen, querying by role and
    accessible name as a person would;
  - Playwright for flows across screens and players.
- **Hidden information:** every new event or view has a test of who can _and can't_ see it.
- Tests are deterministic: fixed seeds, no sleeps, no real clock and no network beyond the
  containers they start.
- Never skip, delete or weaken a test to get a change through. If a behaviour changed, say so in
  the pull request.

## Dependencies

- Add a dependency only when it saves real work. Say why in the pull request.
- Rust dependencies pass `cargo deny check`. Apache-licensed crates take only permissively
  licensed dependencies.
- Pin the minor version, disable default features you don't need, and keep lockfiles committed.
- A dependency used by more than one crate, sibling crates included, is declared once in the root
  `Cargo.toml` under `[workspace.dependencies]`. Crates name it with `workspace = true` and add
  only the features they need.
  On a rebase, regenerate `Cargo.lock` and `pnpm-lock.yaml` instead of merging them by hand.

## Commits and pull requests

- [Conventional Commits](https://www.conventionalcommits.org/): `type(scope): summary`, in the
  imperative and lower case, with no full stop. Types: `feat`, `fix`, `docs`, `test`, `refactor`,
  `perf`, `build`, `ci`, `chore`. The scope is the area: a crate without its prefix (`engine`,
  `stdlib`, `server`), a pack (`fenlight`), or `web`, `ui`, `deploy`, `design` or `adr`. Body
  lines are at most 100 characters and explain why.
- One concern per commit and per pull request. Formatting and refactors go in their own commits,
  and a commit that moves code changes nothing else, so it can be reviewed as a move.
- Sign off every commit (`git commit -s`). Add a `Co-Authored-By:` trailer naming any AI tool that
  helped substantially.
- Fill in the pull request template. A decision of ADR weight gets an ADR
  ([docs/adr/README.md](adr/README.md)).

## What the tools enforce

| Rule                                                                      | Enforced by                                                    |
| ------------------------------------------------------------------------- | -------------------------------------------------------------- |
| Rust formatting                                                           | `rustfmt.toml`, `cargo fmt --check` (pre-commit hook, CI)      |
| No `unsafe`; public items documented; `Debug` everywhere; `pub` is honest | `[workspace.lints.rust]` in `Cargo.toml`                       |
| No `unwrap`, `expect`, `dbg!`, `print!`; reasons on every `allow`         | `[workspace.lints.clippy]` in `Cargo.toml` (tests may unwrap)  |
| Clippy `all` as errors, `pedantic` as warnings promoted in CI             | `Cargo.toml`, `-D warnings` (pre-push hook, CI)                |
| No panics or out-of-bounds indexing in the engine and stdlib              | crate-level `deny` in each `lib.rs`                            |
| No clock, threads, environment or hash maps in the pure crates            | `clippy.toml` in `hushfire-engine`, `-stdlib` and `-schema`    |
| Engine and stdlib build for WebAssembly                                   | CI                                                             |
| Licences, advisories and sources of Rust dependencies                     | `deny.toml`, `cargo deny check` (local checks, CI)             |
| Licence of every file                                                     | `REUSE.toml`, `reuse lint` (local checks, CI)                  |
| TypeScript, Markdown, JSON, YAML and CSS formatting                       | `.prettierrc.json`, Prettier (pre-commit hook, CI)             |
| Strict types                                                              | `tsconfig.base.json`, `pnpm typecheck` (CI)                    |
| Type-aware lint, hooks rules, no brand literal, named exports, no console | `eslint.config.mjs`, `pnpm lint` (CI)                          |
| Features import only from earlier layers                                  | `layers` in `eslint.config.mjs`, `pnpm lint` (CI)              |
| Accessibility                                                             | `axe-core` in Vitest and Playwright (CI)                       |
| Conventional Commits and DCO sign-off                                     | `commitlint.config.mjs`, `scripts/check-signoff.sh` (hook, CI) |
| Editor basics: UTF-8, LF, final newline, indentation                      | `.editorconfig`                                                |
