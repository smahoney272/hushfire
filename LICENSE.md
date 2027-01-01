# Licensing

Hushfire uses different licenses for different parts of the repository, so that each part is as
open as its purpose needs. The full license texts are in [`LICENSES/`](LICENSES/), and
[`REUSE.toml`](REUSE.toml) is the machine-readable source of truth for which license applies to
which path. CI enforces it with [`reuse lint`](https://reuse.software/).

| Part                                                       | Paths                                                                                                                                                                                                                                                            | License                                             | Why                                                                                                                  |
| ---------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| Rules engine and game-definition SDK                       | `crates/hushfire-engine/`, `crates/hushfire-schema/`, `crates/hushfire-stdlib/`, `crates/hushfire-games/`, `crates/hushfire-packs/`, `crates/hushfire-maker/`, `crates/hushfire-board/`, `crates/hushfire-scenario/`, `crates/hushfire-sim/`, `packages/engine/` | [Apache-2.0](LICENSES/Apache-2.0.txt)               | Anyone, including other tools and game designers, can embed the engine freely, with an explicit patent grant.        |
| The platform (server, apps, everything else unless stated) | everything not listed elsewhere                                                                                                                                                                                                                                  | [AGPL-3.0-or-later](LICENSES/AGPL-3.0-or-later.txt) | Anyone who runs a modified Hushfire as a service must share their changes, which keeps the platform community-owned. |
| Official game content and documentation                    | `content/official/`, `content/conformance/`, `docs/`                                                                                                                                                                                                             | [CC BY 4.0](LICENSES/CC-BY-4.0.txt)                 | Designers can remix our roles, rules and docs with attribution.                                                      |
| Code of Conduct                                            | `CODE_OF_CONDUCT.md`                                                                                                                                                                                                                                             | [CC BY-SA 4.0](LICENSES/CC-BY-SA-4.0.txt)           | Adapted from the Contributor Covenant 3.0, under its own license.                                                    |
| Third-party game content                                   | `content/third-party/<pack>/`                                                                                                                                                                                                                                    | The pack's own license                              | Allowed only under the rules in [CONTENT_POLICY.md](CONTENT_POLICY.md).                                              |

## Running your own instance

Whitelabelled instances are a core goal. Changing branding, theme, content packs and providers
through instance configuration is not a modification of the code, so it creates no extra
obligations. If you **modify the code** and let people use it over a network, the AGPL requires
you to offer them your modified source. Hushfire shows a "Source code" link for this, which you
can point at your fork. The project name and logo are covered separately by
[TRADEMARKS.md](TRADEMARKS.md).

## Contributions

Contributions are accepted under the license that applies to the path they change ("inbound =
outbound") and must carry a [Developer Certificate of Origin](https://developercertificate.org/)
sign-off. See [CONTRIBUTING.md](CONTRIBUTING.md).

_This summary is for convenience only. The license texts in `LICENSES/` are what bind you, and
nothing here is legal advice._
