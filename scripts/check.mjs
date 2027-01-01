// Runs the checks a change needs before it's pushed or merged, as fast as this machine allows.
//
//   pnpm check            what your change touches, compared with origin/main (the fast tier)
//   pnpm check --all      every check, as CI runs them (before a pull request merges)
//   pnpm check --hook     clippy and the Rust tests for the whole workspace (the pre-push hook)
//   pnpm check --list     says what it would run, and runs nothing
//   --base <ref>          compare with another ref than origin/main
//
// What makes it faster than running AGENTS.md's list by hand:
//   - The Cargo builds run one after another, because they'd only wait for each other's lock,
//     while formatting, licensing, lint and the web's tests run beside them.
//   - The Rust tests run under cargo-nextest, when it's installed, so test binaries run at the
//     same time rather than one by one.
//   - One Postgres and one Valkey serve every test process, rather than a pair each.
//   - The online browser tests use the server the Rust tests built, rather than building it again
//     with other features. So do the programs that write the TypeScript types.
//   - The pre-push hook passes at once when these same files have already passed.
//   - `pnpm build:engine` builds the board for WebAssembly, so the separate wasm build is skipped.
//
// What keeps it from failing at random: the web's tests and the online browser tests never run
// beside Cargo, and only one run at a time uses the machine, whichever worktree it's from.
//
// Each check's output goes to target/check/<name>.log. Docs: CONTRIBUTING.md#running-the-checks.
import { spawn, spawnSync } from "node:child_process";
import {
  copyFileSync,
  createWriteStream,
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { resolve } from "node:path";
import { freshness } from "../packages/engine/freshness.mjs";

const ROOT = resolve(import.meta.dirname, "..");
const LOGS = resolve(ROOT, "target/check");
/** What the Rust tests' build made, one JSON message a line. */
const BUILT = "target/check/rust-build.jsonl";
const WINDOWS = process.platform === "win32";
const EXE = WINDOWS ? ".exe" : "";

// The same images and passwords as crates/hushfire-server/tests/common/mod.rs.
const POSTGRES_IMAGE = "public.ecr.aws/docker/library/postgres:17-alpine";
const VALKEY_IMAGE = "public.ecr.aws/valkey/valkey:9-alpine";
const VALKEY_PASSWORD = "test-valkey-password";

const GENERATED = [
  "packages/engine/src/generated",
  // Every folder of types the app has, so that a new one is checked too.
  ":(glob)apps/web/src/*/generated/**",
];

// ---------------------------------------------------------------------------------------------
// Arguments

const argv = process.argv.slice(2);
const flag = (name) => argv.includes(name);
const mode = flag("--all") ? "all" : flag("--hook") ? "hook" : "changed";
const listOnly = flag("--list");
const baseIndex = argv.indexOf("--base");
const base = baseIndex >= 0 ? argv[baseIndex + 1] : "origin/main";

// ---------------------------------------------------------------------------------------------
// Helpers

/** Runs a command to completion and returns its output, or null if it failed. */
function capture(command, args) {
  const result = spawnSync(command, args, { cwd: ROOT, encoding: "utf8", shell: WINDOWS });
  return result.status === 0 ? result.stdout : null;
}

const has = (command, args) => capture(command, args) !== null;

/** Every file the change touches: commits since the base, staged, unstaged and new files. */
function changedFiles() {
  const mergeBase = capture("git", ["merge-base", base, "HEAD"])?.trim();
  if (!mergeBase) {
    console.error(`Couldn't compare with ${base}. Fetch it, pass --base <ref>, or use --all.`);
    process.exit(2);
  }
  const lists = [
    capture("git", ["diff", "--name-only", mergeBase, "HEAD"]),
    capture("git", ["diff", "--name-only", "HEAD"]),
    capture("git", ["ls-files", "--others", "--exclude-standard"]),
  ];
  return [...new Set(lists.join("\n").split(/\r?\n/).filter(Boolean))];
}

/** The workspace's crates, by directory, and which crates depend on each. */
function workspace() {
  const metadata = JSON.parse(
    capture("cargo", ["metadata", "--no-deps", "--format-version", "1", "--locked"]) ?? "{}",
  );
  const packages = metadata.packages ?? [];
  const names = new Set(packages.map((p) => p.name));
  const byDirectory = new Map();
  const dependents = new Map(packages.map((p) => [p.name, new Set()]));
  for (const p of packages) {
    const directory = resolve(p.manifest_path, "..")
      .slice(ROOT.length + 1)
      .replaceAll("\\", "/");
    byDirectory.set(directory, p.name);
    for (const d of p.dependencies) {
      if (names.has(d.name) && d.name !== p.name) dependents.get(d.name).add(p.name);
    }
  }
  return { names, byDirectory, dependents };
}

/** The crates a change touches, and every crate that depends on them. */
function affectedCrates(files, { names, byDirectory, dependents }) {
  const everything = [
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "clippy.toml",
    "rustfmt.toml",
    "deny.toml",
    ".config/nextest.toml",
    "deploy/instance.example.toml",
  ];
  if (files.some((f) => everything.includes(f) || f.startsWith(".cargo/"))) return new Set(names);
  const touched = new Set();
  for (const f of files) {
    for (const [directory, name] of byDirectory) {
      if (f.startsWith(`${directory}/`)) touched.add(name);
    }
    // Packs and their translations are compiled into the games.
    if (f.startsWith("content/")) touched.add("hushfire-games");
  }
  const affected = new Set();
  const visit = (name) => {
    if (affected.has(name)) return;
    affected.add(name);
    for (const d of dependents.get(name) ?? []) visit(d);
  };
  touched.forEach(visit);
  return affected;
}

// ---------------------------------------------------------------------------------------------
// What has already passed
//
// Clippy and every Rust test run in both --all and --hook, so a push right after a full run would
// only repeat them. A run that passes with nothing uncommitted records the tree it checked: git's
// hash of every file. The hook passes at once if that's the tree it's asked about.

const PASSED = resolve(
  ROOT,
  capture("git", ["rev-parse", "--git-common-dir"])?.trim() || ".git",
  "hushfire-checked.json",
);
const PASSED_KEPT = 20;

/** The tree of the commit checked out, or null if any file differs from it. */
function cleanTree() {
  if (capture("git", ["status", "--porcelain"]) !== "") return null;
  return capture("git", ["rev-parse", "HEAD:"])?.trim() || null;
}

function passedTrees() {
  try {
    const trees = JSON.parse(readFileSync(PASSED, "utf8"));
    return Array.isArray(trees) ? trees : [];
  } catch {
    return [];
  }
}

/** Records the tree, if it's still what's checked out. */
function recordPass(tree) {
  if (!tree || tree !== cleanTree()) return;
  const others = passedTrees().filter((t) => t !== tree);
  writeFileSync(PASSED, JSON.stringify([tree, ...others].slice(0, PASSED_KEPT)));
}

function alreadyPassed() {
  if (mode !== "hook") return false;
  const tree = cleanTree();
  return tree !== null && passedTrees().includes(tree);
}

// Before looking for tools, which takes seconds.
if (!listOnly && alreadyPassed()) {
  console.log("Clippy and the Rust tests have already passed on exactly these files.");
  process.exit(0);
}

// ---------------------------------------------------------------------------------------------
// The plan

const nextest = has("cargo", ["nextest", "--version"]);
const deny = has("cargo", ["deny", "--version"]);
const reuse = has("reuse", ["--version"]);
const pipx = !reuse && has("pipx", ["--version"]);
const docker = has("docker", ["info", "--format", "{{.ServerVersion}}"]);

let files = [];
let crates = new Set();
let web = true;
let rust = true;
const ws = workspace();
if (mode === "changed") {
  files = changedFiles();
  crates = affectedCrates(files, ws);
  rust = crates.size > 0;
  web = files.some(
    (f) =>
      f.startsWith("apps/") ||
      f.startsWith("packages/") ||
      ["package.json", "pnpm-lock.yaml", "tsconfig.base.json", "eslint.config.mjs"].includes(f),
  );
} else {
  crates = new Set(ws.names);
}
const allCrates = crates.size === ws.names.size;
const touches = (name) => crates.has(name);
// The app runs the board, so the web's checks follow any crate the board is built from.
const engine = touches("hushfire-board");
const server = touches("hushfire-server");
const webChecks = mode === "all" || (mode === "changed" && (web || engine || server));
const screens =
  mode === "all" ||
  (mode === "changed" &&
    (engine || files.some((f) => /^(apps\/web\/(src|e2e|public)|packages\/ui)\//.test(f))));
const rooms =
  mode === "all" ||
  (mode === "changed" &&
    (server || files.some((f) => /^apps\/web\/(src\/(room|spaces)|e2e-online)\//.test(f))));
const cratesArgs = allCrates ? ["--workspace"] : [...crates].sort().flatMap((c) => ["-p", c]);
// The tests are built with the programs that write the TypeScript types, which need this feature.
// Clippy checks the workspace without it, as it ships.
const typed = ["hushfire-games", "hushfire-server"].filter(touches);
const testArgs = [
  ...cratesArgs,
  ...(typed.length > 0 ? ["--features", typed.map((name) => `${name}/ts`).join(",")] : []),
];

/**
 * A check: those in the same `lane` (cargo, web, browser) run one at a time, so a few cores
 * aren't shared by too much at once, and the rest run beside anything. `after` names checks that
 * must finish first, when they're in the plan, and `needs` checks that must also pass. `output`
 * is a file for stdout alone, when another check reads it: in the log, lines of stderr can land
 * in the middle of its lines.
 */
const steps = [];
const step = (name, command, args, options = {}) => steps.push({ name, command, args, ...options });

if (mode !== "hook") {
  if (rust) step("rustfmt", "cargo", ["fmt", "--all", "--check"], { lane: "cargo" });
  step("prettier", "pnpm", [
    "exec",
    "prettier",
    "--check",
    "--cache",
    "--ignore-unknown",
    ...prettierFiles(),
  ]);
  if (reuse) step("reuse", "reuse", ["lint"]);
  else if (pipx)
    step("reuse", "pipx", ["run", "--spec", "reuse[charset-normalizer]", "reuse", "lint"]);
  if (
    deny &&
    (mode === "all" ||
      files.some((f) => /^(Cargo\.(toml|lock)|deny\.toml)$|\/Cargo\.toml$/.test(f)))
  )
    step("cargo-deny", "cargo", ["deny", "check"]);
  // A build from another branch or an older commit is rebuilt too, not only a missing one.
  const built = freshness() === null;
  if (engine || (webChecks && !built))
    step("build-engine", "pnpm", ["build:engine"], { lane: "cargo" });
}
if (rust) {
  step(
    "clippy",
    "cargo",
    ["clippy", ...cratesArgs, "--all-targets", "--locked", "--", "-D", "warnings"],
    { lane: "cargo" },
  );
  // Builds the tests first, and the server binary the online browser tests use. BUILT lists what
  // was built.
  step(
    "rust-build",
    "cargo",
    ["test", ...testArgs, "--no-run", "--locked", "--message-format=json-render-diagnostics"],
    {
      lane: "cargo",
      output: BUILT,
    },
  );
  step(
    "rust-tests",
    "cargo",
    nextest
      ? ["nextest", "run", ...testArgs, "--locked", "--no-fail-fast", "--no-tests=pass"]
      : ["test", ...testArgs, "--locked", "--no-fail-fast"],
    { lane: "cargo" },
  );
  // nextest doesn't run doc tests; `cargo test` above already did.
  if (nextest)
    step("doc-tests", "cargo", ["test", ...testArgs, "--doc", "--locked"], { lane: "cargo" });
}
if (mode !== "hook" && typed.length > 0) {
  // After the checks that read these files, because writing one empties it for a moment.
  step("types", "node", ["scripts/write-types.mjs", BUILT], {
    after: ["eslint", "typecheck", "e2e"],
    needs: ["rust-build"],
  });
  step("types-current", "git", ["diff", "--exit-code", "--stat", "--", ...GENERATED], {
    needs: ["types"],
    before: () => spawnSync("git", ["add", "--intent-to-add", "--", ...GENERATED], { cwd: ROOT }),
    hint: "The generated TypeScript changed. Commit it.",
  });
}
if (mode !== "hook" && engine)
  step("same-games", "node", ["packages/engine/same.mjs", BUILT], {
    needs: ["rust-build", "build-engine"],
  });
if (mode !== "hook" && webChecks) {
  const generated = ["build-engine"];
  step("eslint", "pnpm", ["lint"], { lane: "web", after: generated });
  step("typecheck", "pnpm", ["typecheck"], { lane: "web", after: generated });
  // In the cargo lane, after the Rust tests: while Cargo compiles, vitest's workers can take longer
  // than vitest allows them to start (60 seconds, which can't be changed), whatever their priority.
  // The online browser tests follow, since beside the Rust tests their waits of seconds run out.
  step("web-tests", "pnpm", ["test:web"], { lane: "cargo", after: [...generated, "types"] });
  if (screens)
    step("e2e", "pnpm", ["e2e"], { lane: "browser", after: generated, needs: ["build-engine"] });
  if (rooms) {
    if (docker) step("dev-db", "pnpm", ["dev:db"]);
    step("e2e-online", "pnpm", ["e2e:online"], {
      lane: "cargo",
      after: [...generated, "rust-build", "types"],
      needs: ["build-engine", "dev-db"],
      before: useBuiltServer,
    });
  }
}

/** Prettier checks everything in --all, and only the touched files otherwise. */
function prettierFiles() {
  if (mode === "all") return ["."];
  const existing = files.filter((f) => existsSync(resolve(ROOT, f)));
  return existing.length > 0 ? existing : ["package.json"];
}

/** Points the online browser tests at the server binary the Rust tests built, if they did. */
function useBuiltServer(env) {
  const path = resolve(ROOT, BUILT);
  if (!server || !results.has("rust-build") || !existsSync(path)) return;
  for (const line of readFileSync(path, "utf8").split(/\r?\n/)) {
    if (!line.startsWith("{") || !line.includes('"compiler-artifact"')) continue;
    const { target, profile, executable, features } = JSON.parse(line);
    const wanted =
      target.name === "hushfire-server" &&
      target.kind.includes("bin") &&
      !profile.test &&
      features.includes("simulated-players");
    if (wanted && executable) {
      // A copy, because a later Cargo build of the binary could replace it mid-test.
      const copy = resolve(LOGS, `hushfire-server${EXE}`);
      copyFileSync(executable, copy);
      env.HUSHFIRE_E2E_SERVER = copy;
      return;
    }
  }
}

// ---------------------------------------------------------------------------------------------
// What's missing, and what it means

console.log(
  `Checks: ${mode === "all" ? "everything" : mode === "hook" ? "pre-push" : `what changed since ${base}`}`,
);
if (mode === "changed") {
  console.log(
    `  ${files.length} files changed; crates: ${allCrates ? "all" : [...crates].join(", ") || "none"}`,
  );
}
if (!nextest)
  console.log(
    "  cargo-nextest isn't installed, so the Rust tests run one binary at a time (CONTRIBUTING.md).",
  );
if (!deny && mode === "all")
  console.log("  cargo-deny isn't installed, so dependencies aren't checked (CONTRIBUTING.md).");
if (!reuse && !pipx && mode !== "hook")
  console.log("  reuse isn't installed, so licensing isn't checked (CONTRIBUTING.md).");
if (!docker && rust && server)
  console.log("  Docker isn't running, so the server's tests and online browser tests will fail.");
for (const s of steps) console.log(`  - ${s.name}: ${s.command} ${s.args.join(" ")}`);
if (listOnly) process.exit(0);
if (steps.length === 0) {
  console.log("Nothing to check.");
  process.exit(0);
}

// ---------------------------------------------------------------------------------------------
// Shared containers for the server's tests

let containers = [];

function startContainers(env) {
  if (!docker || !server || !names.has("rust-tests")) return;
  const tag = `hushfire-check-${process.pid}`;
  const run = (name, args) => {
    const id = capture("docker", [
      "run",
      "-d",
      "--rm",
      "--name",
      name,
      "-p",
      "127.0.0.1::" + args.port,
      ...args.run,
    ]);
    if (!id) return null;
    containers.push(name);
    const mapped = capture("docker", ["port", name, `${args.port}/tcp`])?.split(/\r?\n/)[0] ?? "";
    return mapped.slice(mapped.lastIndexOf(":") + 1);
  };
  const postgres = run(`${tag}-postgres`, {
    port: 5432,
    run: [
      "-e",
      "POSTGRES_PASSWORD=postgres",
      POSTGRES_IMAGE,
      "-c",
      "fsync=off",
      "-c",
      "max_connections=1000",
    ],
  });
  const valkey = run(`${tag}-valkey`, {
    port: 6379,
    run: [VALKEY_IMAGE, "valkey-server", "--requirepass", VALKEY_PASSWORD],
  });
  if (!postgres || !valkey) {
    console.log("  Couldn't start the shared Postgres and Valkey, so each test starts its own.");
    return;
  }
  // The image starts Postgres twice: once to set up, then for real, on TCP.
  for (let i = 0; i < 120; i += 1) {
    if (
      has("docker", ["exec", `${tag}-postgres`, "pg_isready", "-h", "127.0.0.1", "-U", "postgres"])
    ) {
      env.HUSHFIRE_TEST_POSTGRES_PORT = postgres;
      env.HUSHFIRE_TEST_VALKEY_PORT = valkey;
      return;
    }
    spawnSync(process.execPath, ["-e", "setTimeout(() => {}, 500)"]);
  }
  console.log("  The shared Postgres didn't start, so each test starts its own.");
}

function stopContainers() {
  // Without -v, the data of each run's Postgres stays on Docker's disk, which it fills after a few hundred runs.
  if (containers.length > 0) {
    spawnSync("docker", ["rm", "-f", "-v", ...containers], { stdio: "ignore" });
  }
  containers = [];
}

// ---------------------------------------------------------------------------------------------
// One run at a time
//
// Every worktree of the repository shares this machine's cores, the dev database and the browser
// tests' fixed ports, so two runs at once starve and break each other. A run takes a lock in the
// git directory the worktrees share, and another waits for it.

const LOCK = resolve(
  ROOT,
  capture("git", ["rev-parse", "--git-common-dir"])?.trim() || ".git",
  "hushfire-check.lock",
);
/** A lock older than this was left by a run that was killed, even if its PID is in use again. */
const LOCK_STALE_MS = 3 * 60 * 60 * 1000;

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

function alive(pid) {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error.code === "EPERM";
  }
}

/** Who holds the lock, and whether they're gone: null if nobody does. */
function lockHolder() {
  let text;
  let age;
  try {
    text = readFileSync(LOCK, "utf8");
    age = Date.now() - statSync(LOCK).mtimeMs;
  } catch {
    return null;
  }
  let holder = null;
  try {
    holder = JSON.parse(text);
  } catch {
    // Written a moment ago and not finished yet, or broken.
  }
  const gone = holder ? !alive(holder.pid) || age > LOCK_STALE_MS : age > 10_000;
  return { text, holder, gone };
}

async function lock() {
  const ours = JSON.stringify({
    pid: process.pid,
    worktree: ROOT,
    mode,
    started: new Date().toISOString(),
  });
  let told = null;
  for (;;) {
    try {
      writeFileSync(LOCK, ours, { flag: "wx" });
      break;
    } catch (error) {
      if (error.code !== "EEXIST") throw error;
    }
    const current = lockHolder();
    if (!current) continue;
    if (current.gone) {
      // Only the lock that was found stale, not one another run has taken since.
      try {
        if (readFileSync(LOCK, "utf8") === current.text) rmSync(LOCK, { force: true });
      } catch {
        // Another run removed it first.
      }
      continue;
    }
    if (told !== current.text) {
      told = current.text;
      const h = current.holder;
      console.log(
        h
          ? `  Waiting for the check running in ${h.worktree} (pid ${h.pid}, ${h.mode}, since ${new Date(h.started).toLocaleTimeString()}).`
          : `  Waiting for the check that holds ${LOCK}.`,
      );
    }
    await sleep(5000);
  }
  process.on("exit", () => {
    try {
      if (JSON.parse(readFileSync(LOCK, "utf8")).pid === process.pid) rmSync(LOCK, { force: true });
    } catch {
      // Already gone.
    }
  });
}

// ---------------------------------------------------------------------------------------------
// Running

await lock();
mkdirSync(LOGS, { recursive: true });
const started = Date.now();
const tree = mode === "changed" ? null : cleanTree();
const results = new Map();
const running = new Set();
const children = new Set();
const busy = { cargo: false, web: false, browser: false };
const names = new Set(steps.map((s) => s.name));
const seconds = (ms) => `${Math.round(ms / 1000)}s`;

process.on("SIGINT", () => {
  for (const child of children) kill(child);
  stopContainers();
  process.exit(130);
});
process.on("exit", stopContainers);

function kill(child) {
  if (WINDOWS) spawnSync("taskkill", ["/pid", String(child.pid), "/t", "/f"], { stdio: "ignore" });
  else child.kill("SIGTERM");
}

function ready(s) {
  if (results.has(s.name) || running.has(s.name)) return false;
  if (s.lane && busy[s.lane]) return false;
  return [...(s.after ?? []), ...(s.needs ?? [])].every((a) => !names.has(a) || results.has(a));
}

function blocked(s) {
  return (s.needs ?? []).find((a) => results.has(a) && results.get(a).status !== "passed");
}

function launch(s) {
  const bad = blocked(s);
  if (bad) {
    results.set(s.name, { status: "skipped", ms: 0, because: bad });
    console.log(`  skip  ${s.name} (${bad} failed)`);
    return;
  }
  const env = { ...shared };
  s.before?.(env);
  running.add(s.name);
  if (s.lane) busy[s.lane] = true;
  const log = createWriteStream(resolve(LOGS, `${s.name}.log`));
  const begun = Date.now();
  console.log(`  start ${s.name}`);
  const child = spawn(s.command, s.args, { cwd: ROOT, env, shell: WINDOWS });
  children.add(child);
  const output = s.output ? createWriteStream(resolve(ROOT, s.output)) : log;
  child.stdout.pipe(output, { end: false });
  child.stderr.pipe(log, { end: false });
  child.on("close", async (code) => {
    children.delete(child);
    // Written out in full before another check reads them.
    await Promise.all(
      [...new Set([log, output])].map((file) => new Promise((done) => file.end(done))),
    );
    running.delete(s.name);
    if (s.lane) busy[s.lane] = false;
    const status = code === 0 ? "passed" : "failed";
    results.set(s.name, { status, ms: Date.now() - begun });
    console.log(
      `  ${status === "passed" ? "pass " : "FAIL "} ${s.name} (${seconds(Date.now() - begun)})`,
    );
    schedule();
  });
}

function schedule() {
  // A skipped check can free others, so look again until nothing more starts.
  for (let more = true; more;) {
    more = false;
    for (const s of steps) {
      if (ready(s)) {
        launch(s);
        more = true;
      }
    }
  }
  if (results.size === steps.length && !finished) finish();
}

let finished = false;

function finish() {
  finished = true;
  console.log(`\nDone in ${seconds(Date.now() - started)}.`);
  const failed = steps.filter((s) => results.get(s.name).status === "failed");
  for (const s of failed) {
    const path = resolve(LOGS, `${s.name}.log`);
    const tail = readFileSync(path, "utf8").split(/\r?\n/).slice(-30).join("\n");
    console.log(`\n--- ${s.name} failed: ${path}\n${tail}`);
    if (s.hint) console.log(s.hint);
  }
  for (const s of steps) {
    const r = results.get(s.name);
    console.log(`  ${r.status.padEnd(7)} ${seconds(r.ms).padStart(5)}  ${s.name}`);
  }
  const passed = steps.every((s) => results.get(s.name).status === "passed");
  if (passed) recordPass(tree);
  process.exitCode = passed ? 0 : 1;
}

// Everything the checks run with, the shared containers included.
const shared = { ...process.env, CARGO_TERM_COLOR: "never", FORCE_COLOR: "0" };
startContainers(shared);
schedule();
