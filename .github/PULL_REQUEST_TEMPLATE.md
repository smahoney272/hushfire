## What and why

<!-- What does this change do, and why? Link the issue or ADR: "Closes #123". -->

## How it was tested

<!-- Tests added or changed, and anything you checked by hand. -->

## Checklist

- [ ] The code follows the [coding standards](../docs/coding-standards.md).
- [ ] Tests cover the change. A bug fix includes a test that failed before the fix.
- [ ] New events or views have tests showing who can and can't see them (hidden information).
- [ ] UI changes meet [ADR 0005](../docs/adr/0005-accessibility.md): keyboard and screen reader tested, colour is never the only signal, reduced motion is respected, and `axe-core` passes.
- [ ] No hard-coded branding in user-facing code: name, logo, theme and copy come from instance config.
- [ ] Any game content is original or admitted under [CONTENT_POLICY.md](../CONTENT_POLICY.md), with its provenance recorded.
- [ ] New dependencies are justified here and pass `cargo deny check`.
- [ ] Significant decisions are recorded as an ADR in `docs/adr/`.
- [ ] The guide for this feature's audience is updated ([docs/README.md](../docs/README.md)).
- [ ] Every commit is signed off (`git commit -s`).

## AI assistance

- [ ] An AI tool helped substantially with this PR: <!-- which one, and for what -->

I have reviewed and understand every line of this change ([AI_POLICY.md](../AI_POLICY.md)).
