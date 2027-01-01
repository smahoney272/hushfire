# Governance

Hushfire is young, and its governance is simple. This page says how decisions are made today and
how that will change as people join.

## Roles

- **Contributors** are anyone who opens an issue, reviews a change or sends a pull request.
- **Maintainers** can merge pull requests and triage issues. They review changes against
  [CONTRIBUTING.md](CONTRIBUTING.md) and the [coding standards](docs/coding-standards.md), and
  are listed in [`.github/CODEOWNERS`](.github/CODEOWNERS) for the areas they look after.
- **The project lead** founded the project, sets its direction and has the final say when
  maintainers can't agree. Today the project lead is the only maintainer: Scott Mahoney
  ([@smahoney272](https://github.com/smahoney272)).

## How decisions are made

- **Everyday changes** are decided in pull requests. A maintainer merges a change once every
  check is green and it has been reviewed.
- **Significant technical decisions** are written up as an
  [Architecture Decision Record](docs/adr/README.md), proposed in a pull request and discussed
  there. The project lead accepts or rejects them. A decision that changes an accepted ADR needs
  a new ADR.
- **Policies** (licensing, content, conduct, security, trademarks and AI use) change only with the
  project lead's approval, in a pull request that says why.
- Discussion happens in public, in issues and pull requests, except for security reports and
  conduct reports, which are private ([SECURITY.md](SECURITY.md),
  [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)).

## Becoming a maintainer

A contributor who has made sustained, good-quality contributions and reviews, and who follows the
Code of Conduct, can be invited by the project lead to become a maintainer of an area. Maintainers
who are inactive for six months may be moved to emeritus status, with thanks.

## Changing this document

As the project grows, this model is expected to move towards a group of maintainers deciding by
consensus. Changes to this page follow the policy process above.
