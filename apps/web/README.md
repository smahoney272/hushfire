# Web app

The Hushfire progressive web app: React, TypeScript and Vite, installable and usable offline.
It runs a whole game in person, on the Narrator's own device (`src/in-person`). Around that are
instance theming, translation, display settings, and the table screen's circle and list views on
sample data until the online room.

The in-person board runs the rules engine as WebAssembly, so build that first, and again after
changing the Rust crates: `pnpm build:engine`. The game's own words are Fluent text from the
standard library and the pack, read by `src/game/wording.ts`. The app's words are in
`src/i18n`.

```sh
pnpm --filter @hushfire/web dev     # http://localhost:5173
pnpm --filter @hushfire/web test    # Vitest, with axe-core on every screen
pnpm --filter @hushfire/web e2e     # Playwright: axe in both themes, keyboard, reflow, offline
pnpm dev:db && pnpm e2e:online      # whole games in online rooms, with the real server, Postgres and Valkey
```

Set `PW_CHROMIUM_PATH` to run the Playwright tests with a Chromium you already have.

## Instance configuration

Everything that names or brands an instance comes from the instance file (ADR 0004): the same
TOML file the server reads. By default the build reads `deploy/instance.example.toml`, whose
comments explain each field. Point `HUSHFIRE_INSTANCE_CONFIG` at another file (relative to this
folder, or absolute) to build a different instance. Only the public sections reach the bundle.

The build stops with every problem listed if the file is invalid, including a colour override
that fails the contrast rules, with a passing shade suggested.

The format is defined by the server's Rust types (`crates/hushfire-server/src/config/mod.rs`), and
`src/instance/schema.ts` mirrors them. Both test suites check against the shared fixtures in
`crates/hushfire-server/fixtures/instance`, so a change on one side only fails the other's tests.

| Section       | What it sets                                                                                   |
| ------------- | ---------------------------------------------------------------------------------------------- |
| `identity`    | `name`, `short_name` (12 characters at most) and `description`: the header, titles, the PWA.   |
| `icons`       | `favicon`, `app` and `maskable`: paths under `public/`, or https URLs. Optional.               |
| `links`       | `source_code` (required, AGPL section 13), and optional `terms`, `privacy`, `community_rules`. |
|               | `support` may be an https page or a `mailto:` address.                                         |
| `attribution` | `show = "shown"` or `"hidden"`: "Powered by Hushfire" in the footer.                           |
| `theme`       | `default` (`system`, `night` or `day`), and `[theme.night]` and `[theme.day]` colour overrides |
|               | of `ember`, `ember-fill`, `on-ember`, `ember-mark` and `smoke`.                                |
| `content`     | `default_locale`, the starting language, and `enabled_games` (not used yet).                   |

## Rules the code keeps

- Every user-facing string is in `src/i18n/locales/en.json`, and keys are type-checked. A test
  fails if code asks for a key that doesn't exist.
- ESLint rejects the literal "Hushfire" in source: the instance name comes from config.
- Colours come from the theme's custom properties, never hex values in components.
- A state is never shown by colour alone: every seat state has a shape and words.
