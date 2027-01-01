// Says whether pkg/, the rules engine built for WebAssembly, still matches the Rust it was built
// from. `pnpm build:engine` records a fingerprint of that Rust beside what it writes, and tests
// compare it with the Rust as it is now, so a stale build says so rather than failing with errors
// about missing properties.
import { createHash } from "node:crypto";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { relative, resolve } from "node:path";

const here = import.meta.dirname;
const root = resolve(here, "../..");

/** Where the build writes. */
export const pkg = resolve(here, "pkg");
/** The file in pkg/ that holds the fingerprint of what it was built from. */
export const stamp = resolve(pkg, "source.sha256");

/** Files that change every crate's build. */
const SHARED = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml"];
/** Packs and their translations, which the games compile in. Releases are records, not inputs. */
const CONTENT = ["content/official", "content/conformance"];

/** The workspace crates the board is built from: itself and its dependencies, not dev ones. */
function crates() {
  const found = new Set();
  const visit = (name) => {
    if (found.has(name)) return;
    const manifest = resolve(root, "crates", name, "Cargo.toml");
    if (!existsSync(manifest)) return;
    found.add(name);
    let section = "";
    for (const line of readFileSync(manifest, "utf8").split(/\r?\n/)) {
      const header = /^\s*\[(.+)\]\s*$/.exec(line);
      if (header) section = header[1];
      else if (/(^|\.)dependencies$/.test(section) && !section.endsWith("dev-dependencies")) {
        const dependency = /^\s*(hushfire-[a-z]+)\b/.exec(line);
        if (dependency) visit(dependency[1]);
      }
    }
  };
  visit("hushfire-board");
  return [...found].sort();
}

/** Every file under `directory`, leaving out each crate's tests, which aren't built into pkg/. */
function walk(directory, files) {
  if (!existsSync(directory)) return;
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    const path = resolve(directory, entry.name);
    if (entry.isDirectory()) {
      if (!["tests", "benches", "target"].includes(entry.name)) walk(path, files);
    } else if (entry.isFile()) files.push(path);
  }
}

/** A fingerprint of the Rust, and the packs, that pkg/ is built from. */
export function fingerprint() {
  const files = SHARED.map((f) => resolve(root, f)).filter((f) => existsSync(f));
  for (const name of crates()) walk(resolve(root, "crates", name), files);
  for (const directory of CONTENT) walk(resolve(root, directory), files);
  const hash = createHash("sha256");
  for (const file of files.sort()) {
    // Line endings follow the checkout, so the same commit gives the same fingerprint anywhere.
    const bytes = readFileSync(file).toString("latin1").replaceAll("\r\n", "\n");
    hash.update(`${relative(root, file).replaceAll("\\", "/")}\0${bytes}\0`, "latin1");
  }
  return hash.digest("hex");
}

/**
 * What's wrong with pkg/, `missing` or `stale`, with a sentence that says what to run, or `null`
 * when it matches the Rust.
 */
export function freshness() {
  if (!existsSync(resolve(pkg, "board_bg.wasm")) || !existsSync(resolve(pkg, "board.js"))) {
    return {
      kind: "missing",
      message: "The WASM engine isn't built: run `pnpm build:engine` from the repository's root.",
    };
  }
  const recorded = existsSync(stamp) ? readFileSync(stamp, "utf8").trim() : null;
  if (recorded !== fingerprint()) {
    const when = statSync(resolve(pkg, "board_bg.wasm")).mtime.toISOString();
    return {
      kind: "stale",
      message:
        `WASM bundle is stale: the Rust changed since it was built (${when}). ` +
        "Run `pnpm build:engine` from the repository's root.",
    };
  }
  return null;
}
