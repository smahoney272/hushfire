# Making a release

For whoever looks after the project. A release is a tag on `main`: GitHub Actions does the rest ([ADR 0173](adr/0173-releases-and-update-checks.md)).

1. **Run what's too slow for every change:** the nightly runs, the load runs and the mutation tests ([CONTRIBUTING.md](../CONTRIBUTING.md#running-the-checks)).
2. **Choose the version.** It's `1.2.0` if something was added, `1.2.1` if things were only fixed, and `2.0.0` if operators have to do something when they
   update, or if apps people have installed stop working.
3. **Prepare it,** on a branch of its own:

   ```sh
   node scripts/release.mjs prepare 1.2.0
   ```

   That sets the version, and moves what's under Unreleased in [the changelog](../CHANGELOG.md) to it. Read what's there as an operator would, and change it
   until it says what they need to know. **Put anything that fixes a security problem under a `### Security` heading.** That's what tells operators' consoles to
   say so.

4. **Merge it,** and wait for `main`'s checks to pass.
5. **Tag it,** on `main`:

   ```sh
   git tag -s v1.2.0 -m "1.2.0"
   git push origin v1.2.0
   ```

The workflow checks that the tag, the version and the changelog agree and that the commit's checks passed. It then builds and signs the images, and publishes
the release with a bundle of the files operators need. Every instance's console says it's out within a day.

- **To try a release first,** give it a version such as `1.2.0-rc.1`. Nobody's console mentions it, and people who follow `1` or `1.2` don't get it.
- **If it's wrong,** release another. Never move a tag: people have checked what's behind it.
- **A security fix** is prepared in private and announced with the release, as [SECURITY.md](../SECURITY.md) says.
