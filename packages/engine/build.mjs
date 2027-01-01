// Builds the rules engine for WebAssembly, into pkg/. Run it with `pnpm build:engine` from the
// repository's root, after a change to the Rust crates. CI does the same.
import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { fingerprint, pkg, stamp } from "./freshness.mjs";
import { check, measure } from "./src/size.ts";

const here = import.meta.dirname;
const root = resolve(here, "../..");

/** Runs a command and returns what it wrote, or stops with what to do. */
function run(command, args, help) {
  const result = spawnSync(command, args, {
    cwd: root,
    encoding: "utf8",
    stdio: ["inherit", "pipe", "inherit"],
  });
  if (result.error || result.status !== 0) {
    console.error(`\n${help}`);
    process.exit(1);
  }
  return result.stdout;
}

// The tool has to be the same version as the library the crate is built with.
const lock = readFileSync(resolve(root, "Cargo.lock"), "utf8");
const version = /name = "wasm-bindgen"\nversion = "([^"]+)"/.exec(lock.replaceAll("\r\n", "\n"))[1];
const install = `Install the matching tool with: cargo install wasm-bindgen-cli --version ${version} --locked`;
const tool = process.env.WASM_BINDGEN ?? "wasm-bindgen";
const found = run(tool, ["--version"], install).trim();
if (found !== `wasm-bindgen ${version}`) {
  console.error(`Found ${found}, and the engine needs ${version}. ${install}`);
  process.exit(1);
}

// Taken before the build, so a change made while it runs still counts as unbuilt.
const source = fingerprint();
const target = "wasm32-unknown-unknown";
run(
  "cargo",
  ["build", "-p", "hushfire-board", "--target", target, "--profile", "wasm", "--locked"],
  "The engine didn't build. CONTRIBUTING.md says how to set up Rust.",
);
const metadata = run("cargo", ["metadata", "--no-deps", "--format-version", "1"], "");
const built = resolve(JSON.parse(metadata).target_directory, target, "wasm/hushfire_board.wasm");
run(
  tool,
  ["--target", "web", "--remove-name-section", "--out-name", "board", "--out-dir", pkg, built],
  "The engine's JavaScript wasn't written.",
);
const { says, over } = check(measure(readFileSync(resolve(pkg, "board_bg.wasm"))));
console.log(says);
if (over.length > 0) {
  console.error(
    `\n${over.join("\n")}\nMake it smaller, or raise the limit in packages/engine/src/size.ts and say why.`,
  );
  process.exit(1);
}
// Lets tests tell when pkg/ no longer matches the Rust (freshness.mjs).
writeFileSync(stamp, `${source}\n`);
