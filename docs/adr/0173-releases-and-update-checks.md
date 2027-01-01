# 0173. Releases, and how an instance hears of them

- Status: Accepted
- Date: 2026-12-31

## Context

[instances.md section 7](../design/instances.md#7-updates-and-versions) asks for semantic versions, a changelog, signed images and an update check that's the only request an instance makes on its own. It leaves open where the check asks, what it says and how images are signed.

## Decision

- **A release is a signed tag on `main`.** A workflow checks that its checks passed, builds the images and publishes them. Nobody builds a release on their own computer.
- **Images are signed by the workflow itself,** with Sigstore, and have a record of the commit they came from. There's no signing key to keep or lose.
- **What instances are told is a file of the latest release,** `release.json`: its version, the latest version that fixed a security problem, and where its notes are. It comes from the changelog, so a `### Security` heading is all it takes to tell everyone.
- **An instance asks when an operator opens the console,** and at most once a day. The request says nothing about the instance, not even its version. It works out for itself whether the release is newer.
- **The console says so and does nothing more.** It names the version, says if a security problem has been fixed since the one it runs, and links to the notes. A link that leads away from the feed's own site isn't shown.
- **Operators can turn it off** with `check = false` under `[updates]`, and an instance that runs a changed version can name a feed of its own.
- **A bundle comes with each release:** the Compose file, its settings and the operators' guide, so nobody needs the source to run an instance.

## Consequences

- GitHub sees the address of each instance whose operator looks at the console, and nothing about the people on it. The operators' guide says so.
- An instance whose operators never look never hears. Emailing them would tell more people, and can come later.
- The workflow can't run until GitHub Actions is on, so it's untried until the first release candidate.
- The feed's address has the repository's owner in it. It changes if the project moves, and GitHub sends the old address on to the new one as long as nobody takes the old name.

## Alternatives considered

- **A server of the project's own.** It would see every instance, need looking after for ever, and could tell operators anything if someone took it over.
- **Asking the registry which image is the latest.** It doesn't say whether a security problem was fixed.
- **Updating by itself.** An instance's operator chooses when games are interrupted, and a bad release would reach everyone at once.
- **A signing key.** Whoever got it could sign anything, and losing it strands everyone who checks.
