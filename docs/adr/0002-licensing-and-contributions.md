# 0002. Licensing and contributions

- Status: Accepted
- Date: 2026-12-16

## Context

Hushfire exists partly because a community's favorite game sat behind one owner. The platform
should stay community-owned. At the same time, the engine should be easy for other tools and
designers to adopt, and official content should be easy to remix.

## Decision

- **Engine and game-definition SDK: Apache-2.0.** Permissive, with an explicit patent grant, so
  any project can embed it.
- **Platform (server, apps, everything else by default): AGPL-3.0-or-later.** Anyone who runs a
  modified version as a network service must offer their source.
- **Official content and documentation: CC BY 4.0.**
- **Contributor Covenant 3.0** as the Code of Conduct (CC BY-SA 4.0).
- **Machine-checked licensing with [REUSE](https://reuse.software/):** `REUSE.toml` maps paths to
  licenses, the full texts live in `LICENSES/`, and CI runs `reuse lint`.
- **Contributions:** inbound = outbound, certified by a **Developer Certificate of Origin**
  sign-off on every commit and checked by CI and a commit-msg hook. Bot commits are exempt.
- **Dependencies** must use licenses compatible with both Apache-2.0 and AGPL-3.0, enforced by
  `cargo deny`.

## Consequences

- Code can move from Apache areas into AGPL areas, but not back without every author's consent.
  The engine therefore can't depend on server crates.
- Whitelabelling through configuration triggers no AGPL obligations. Modifying the code and
  hosting it does, and the platform shows a configurable "Source code" link to make that easy.
- DCO is lighter than a CLA and keeps trust high. The trade-off is that the project can't
  relicense without contributors' consent, which we consider a feature.
- AI-assisted commits still need a human sign-off (see `AI_POLICY.md`).

## Alternatives considered

- **AGPL for everything.** This would stop other tools from embedding the engine.
- **MIT or Apache for everything.** This lets a company take the whole platform closed as a
  hosted service.
- **A CLA.** It allows relicensing but costs contributor trust and adds friction.
