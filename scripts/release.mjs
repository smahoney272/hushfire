// Makes a release (docs/releasing.md).
//
//   node scripts/release.mjs prepare 1.2.0   puts the version in Cargo.toml and Cargo.lock, and today's date in the changelog
//   node scripts/release.mjs check 1.2.0     fails unless the repository is ready to be released as that
//   node scripts/release.mjs notes 1.2.0     prints what's in it, from the changelog
//   node scripts/release.mjs feed 1.2.0      prints what instances are told when they look for a newer release
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const ROOT = resolve(import.meta.dirname, "..");
const UNRELEASED = "## [Unreleased]";

/** Whether it's a version as Semantic Versioning writes them, such as 1.2.0 or 1.2.0-rc.1. */
export const isVersion = (text) =>
  /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$/.test(text);

/** Every version in a changelog and what's under it, newest first. */
export function sections(changelog) {
  const parts = changelog.split(/^## \[([^\]]+)\].*$/m);
  const found = [];
  for (let at = 1; at < parts.length; at += 2)
    found.push({ version: parts[at], text: parts[at + 1].trim() });
  return found;
}

/** The changelog with what's unreleased under a version. */
export function dated(changelog, version, date) {
  if (!sections(changelog)[0]?.text) throw new Error("Nothing is under Unreleased.");
  if (sections(changelog).some((one) => one.version === version))
    throw new Error(`The changelog has ${version} already.`);
  return changelog.replace(UNRELEASED, `${UNRELEASED}\n\n## [${version}] - ${date}`);
}

/** Cargo.toml with every crate of ours at a version. */
export function versioned(manifest, version) {
  const [, old] = /^\[workspace\.package\]\nversion = "([^"]+)"$/m.exec(manifest) ?? [];
  if (!old) throw new Error("Cargo.toml has no [workspace.package] version.");
  return manifest
    .replace(
      `[workspace.package]\nversion = "${old}"`,
      `[workspace.package]\nversion = "${version}"`,
    )
    .replace(/^(hushfire-[a-z]+ = \{ path = "[^"]+", version = )"[^"]+"/gm, `$1"${version}"`);
}

/** What instances are told (crates/hushfire-server/src/updates.rs). */
export function feed(changelog, version, repository) {
  const released = sections(changelog).filter((one) => isVersion(one.version));
  const from = released.findIndex((one) => one.version === version);
  if (from < 0) throw new Error(`The changelog doesn't have ${version}.`);
  const fixed = released.slice(from).find((one) => /^### Security$/m.test(one.text));
  return {
    version,
    ...(fixed ? { security: fixed.version } : {}),
    notes: `${repository}/releases/tag/v${version}`,
  };
}

const read = (file) => readFileSync(resolve(ROOT, file), "utf8").replaceAll("\r\n", "\n");

function main([command, version]) {
  if (!version || !isVersion(version)) throw new Error("Say which version, such as 1.2.0.");
  const changelog = read("CHANGELOG.md");
  const manifest = read("Cargo.toml");
  const notes = sections(changelog).find((one) => one.version === version)?.text;
  switch (command) {
    case "prepare":
      writeFileSync(
        resolve(ROOT, "CHANGELOG.md"),
        dated(changelog, version, new Date().toISOString().slice(0, 10)),
      );
      writeFileSync(resolve(ROOT, "Cargo.toml"), versioned(manifest, version));
      execFileSync("cargo", ["update", "--workspace", "--offline"], {
        cwd: ROOT,
        stdio: "inherit",
      });
      break;
    case "check":
      if (versioned(manifest, version) !== manifest)
        throw new Error(`Cargo.toml isn't at ${version}. Run \`prepare\` first.`);
      if (!notes) throw new Error(`The changelog says nothing about ${version}.`);
      break;
    case "notes":
      if (!notes) throw new Error(`The changelog says nothing about ${version}.`);
      console.log(notes);
      break;
    case "feed": {
      const [, repository] = /^repository = "([^"]+)"$/m.exec(manifest) ?? [];
      console.log(JSON.stringify(feed(changelog, version, repository)));
      break;
    }
    default:
      throw new Error("Say what to do: prepare, check, notes or feed.");
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    main(process.argv.slice(2));
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
