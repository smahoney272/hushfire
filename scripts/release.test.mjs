// Run with `pnpm test:scripts`.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { test } from "node:test";
import { dated, feed, isVersion, sections, versioned } from "./release.mjs";

const changelog = `# Changelog

## [Unreleased]

### Added

- A thing.

## [1.1.0] - 2027-02-01

### Security

- A hole.

## [1.0.0] - 2027-01-01

- The first.
`;

test("versions are as Semantic Versioning writes them", () => {
  for (const good of ["0.1.0", "1.10.2", "2.0.0-rc.1"]) assert.ok(isVersion(good), good);
  for (const bad of ["1.0", "v1.0.0", "01.0.0", "1.0.0-", "1.0.0 ", "1.0.0;ls"])
    assert.ok(!isVersion(bad), bad);
});

test("what's unreleased goes under the version, and new work starts afresh", () => {
  const now = sections(dated(changelog, "1.2.0", "2027-03-01"));
  assert.deepEqual(
    now.map((one) => one.version),
    ["Unreleased", "1.2.0", "1.1.0", "1.0.0"],
  );
  assert.equal(now[0].text, "");
  assert.equal(now[1].text, "### Added\n\n- A thing.");
});

test("a version isn't released twice, or with nothing in it", () => {
  assert.throws(() => dated(changelog, "1.1.0", "2027-03-01"), /already/);
  const again = dated(changelog, "1.2.0", "2027-03-01");
  assert.throws(() => dated(again, "1.3.0", "2027-03-02"), /Nothing/);
});

test("instances hear which release last fixed a security problem", () => {
  const at = "https://example.org/hushfire";
  const next = dated(changelog, "1.2.0", "2027-03-01");
  assert.deepEqual(feed(next, "1.2.0", at), {
    version: "1.2.0",
    security: "1.1.0",
    notes: "https://example.org/hushfire/releases/tag/v1.2.0",
  });
  assert.equal(feed(next, "1.1.0", at).security, "1.1.0");
  // A fix that came later says nothing about an older release.
  assert.equal("security" in feed(next, "1.0.0", at), false);
  assert.throws(() => feed(next, "3.0.0", at), /doesn't have/);
});

test("the repository's own files are ones it can read", () => {
  const read = (file) =>
    readFileSync(resolve(import.meta.dirname, "..", file), "utf8").replaceAll("\r\n", "\n");
  const manifest = versioned(read("Cargo.toml"), "9.8.7");
  assert.equal(manifest.match(/"9\.8\.7"/g).length, 1 + manifest.match(/^hushfire-/gm).length);
  assert.equal(sections(read("CHANGELOG.md"))[0].version, "Unreleased");
});
