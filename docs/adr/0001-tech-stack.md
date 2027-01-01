# 0001. Technology stack

- Status: Accepted
- Date: 2026-12-16
- Amended: 2026-12-28 (the WebAssembly the app ships is tested in place of `wasm-bindgen-test`)

## Context

Hushfire needs:

- a rules engine that runs any social deduction game, deterministically, both on a server
  (authoritative online play) and on a phone with no connection (in-person facilitator mode);
- realtime game rooms with strict hidden information, where each player sees only their
  projection;
- a public game directory (search, filters by game system, scheduled games, join requests) that
  scales efficiently;
- voice and video through pluggable providers (LiveKit, Discord) and game-driven channels and
  breakout rooms;
- self-hosting and whitelabelling (ADR 0004), so that operating an instance is cheap.

## Decision

**Rust for the engine and server, with the engine compiled to WebAssembly for the client.
React + TypeScript for the client, as a progressive web app.**

| Area              | Choice                                                                                                                                                                                |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Rules engine      | `hushfire-engine` crate: pure, deterministic, event-sourced, no I/O. Native on the server, `wasm32-unknown-unknown` in the browser via `wasm-bindgen`.                                |
| Game definitions  | Data files validated against a schema generated from Rust types (`hushfire-schema`), so designers get editor autocomplete.                                                            |
| Custom role logic | An embedded, sandboxed scripting language for abilities that data alone can't express. Rhai, chosen after a trial ([ADR 0018](0018-pack-scripting-language.md)).                      |
| Server            | `axum` on `tokio`. HTTP API plus WebSocket game rooms. The server is authoritative and sends per-player projections.                                                                  |
| Data              | PostgreSQL via `sqlx` (queries checked by tests that run them on a real Postgres). Valkey for presence, pub/sub, rate limiting and routing rooms across nodes.                        |
| Directory search  | Postgres indexes and full-text search first. A dedicated search engine only if measurements demand it.                                                                                |
| Auth              | OAuth/OIDC with Discord as a first-class provider. Library chosen in the design doc.                                                                                                  |
| Voice and video   | A provider-adapter interface. LiveKit (self-hostable, tokens minted by the server), a Discord bot that manages voice channels, and "none" for in-person play.                         |
| Client            | React + TypeScript (strict) + Vite, TanStack Router, accessible headless UI primitives, an installable offline PWA. Engine types are generated from Rust rather than written by hand. |
| Observability     | `tracing`, with OpenTelemetry export.                                                                                                                                                 |
| Self-hosting      | Container images and Docker Compose.                                                                                                                                                  |

**Testing:** `cargo-nextest`, `proptest` for engine invariants (determinism, replay equivalence,
visibility), `insta` snapshots of projections, `pnpm test:same` (games come out the same in Rust and in the WebAssembly the app ships), Testcontainers for real
Postgres and Valkey, Vitest and Testing Library for the client, and Playwright for multi-player
end-to-end tests. Mutation testing (`cargo-mutants`) on the engine once it has substance.

**Quality gates (CI and git hooks):** rustfmt, clippy (pedantic, warnings denied), cargo-deny
(licenses, advisories, sources), REUSE lint, Prettier, Conventional Commits, DCO sign-off and
CodeQL. ESLint (typescript-eslint, type-aware) joins when `apps/web` is created.

## Consequences

- One engine implementation serves online and offline play, so the rules can't diverge between
  them.
- Rust's type system can enforce game invariants and the projection boundary at compile time.
- A Rust server has a low memory footprint per game room, which keeps self-hosted instances
  cheap.
- Contributing is harder than with a TypeScript-only stack. We offset this with strong docs,
  generated TypeScript types and keeping the client in TypeScript.
- Generating TypeScript types from Rust needs a tool (for example `tsify` or `ts-rs`), chosen
  when the client is scaffolded.
- WASM bundle size needs watching. `pnpm build:engine` fails when it's over its budget
  (`packages/engine/src/size.ts`).

## Alternatives considered

- **TypeScript full-stack.** Shares the engine just as easily and has the largest contributor
  pool, but gives weaker guarantees and costs more to run per room. Recommended at the time,
  but the maintainers chose Rust.
- **Elixir/Phoenix.** Excellent for realtime rooms and presence, but the engine couldn't run
  offline on the client without a second implementation.
- **SvelteKit for the client.** Pleasant to write and lighter, but has a smaller ecosystem for
  realtime and voice components and a smaller contributor pool.
