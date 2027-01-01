# Hushfire

**An open-source, system-agnostic platform for running social deduction games**: online or around
a real table, fully automated or run by a human Narrator, under your own brand.

## What it does

Hushfire is a game-agnostic engine plus a full platform around it:

- **Any game system.** Games are defined as data: roles, teams, phases, abilities, visibility and
  win conditions. Classic Mafia/Werewolf-style games, Narrator-led games with misinformation
  and secret abilities, and custom homebrew packs all run on the same engine.
- **Any level of automation.** Every decision point can be resolved by the rules or handed to a
  human Narrator, from a fully automated online game to an offline assistant at a real table.
- **Online and in person.** Realtime rooms with public, private and team channels, text chat,
  optional voice and cameras through LiveKit, and Discord integration for channels, voice,
  listings and roles. The offline mode runs directly on a Narrator's phone in WebAssembly.
- **Communities and safety.** Accounts (email, passkeys or Discord), spaces and groups with custom
  roles, game listings and waitlists, reporting, moderation tools, blocks and a chained audit log.
- **Whitelabel by design.** Run your own instance with your own name, logo, colours, copy, content
  packs and providers through configuration—no fork required.
- **Fair hidden information.** The server owns game state, and each client only ever receives its
  projection: exactly what the rules let that player know.
- **Accessible by default.** Built to WCAG 2.2 AA plus selected AAA criteria, playable by keyboard
  and screen reader, with colour-vision, high-contrast and reduced-motion support.

## Quick start

### Self-hosting an instance

See [deploy/README.md](deploy/README.md) to run Hushfire with Docker Compose (including HTTPS and
optional voice).

### Running locally for development

You'll need Rust (pinned in `rust-toolchain.toml`), Node.js 24 LTS, pnpm and Docker:

```sh
pnpm install
pnpm build:engine
pnpm dev
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for prerequisites, testing commands and how to seed a local
admin account.

## Documentation

- [Players and Narrators](docs/players/README.md) — hosting, joining, running games, accessibility
- [Instance operators](docs/operators/README.md) — deployment, branding, safety, voice, Discord, backups
- [Pack authors](docs/pack-authors/README.md) — pack format, ability patterns, scripts, scenarios
- [Architecture and design](docs/design/README.md) — how the engine, server and apps fit together
- [Decision records](docs/adr/README.md) — architectural choices and their trade-offs

## Tech

Rust (an [axum](https://github.com/tokio-rs/axum) server, and a deterministic rules engine that
also compiles to WebAssembly) with a React + TypeScript progressive web app. See
[ADR 0001](docs/adr/0001-tech-stack.md).

## Contributing

Start with [CONTRIBUTING.md](CONTRIBUTING.md) and the [coding standards](docs/coding-standards.md).
How decisions are made is in [GOVERNANCE.md](GOVERNANCE.md), and where to ask for help is in
[SUPPORT.md](SUPPORT.md). Please read the [Code of Conduct](CODE_OF_CONDUCT.md)
and the [content and IP policy](CONTENT_POLICY.md). AI-assisted contributions are welcome under the
[AI usage policy](AI_POLICY.md).

## License

Engine and SDK: Apache-2.0. Platform: AGPL-3.0-or-later. Official content and docs: CC BY 4.0.
Details in [LICENSE.md](LICENSE.md). Name and logo: [TRADEMARKS.md](TRADEMARKS.md).
