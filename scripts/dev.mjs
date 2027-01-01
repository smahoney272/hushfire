// Local development runner: starts persistent Postgres and Valkey, runs migrations + seed,
// and launches hushfire-server alongside the Vite web app.
import { spawn, spawnSync } from "node:child_process";
import { isAbsolute, relative, resolve } from "node:path";

const ROOT = resolve(import.meta.dirname, "..");
const COMPOSE_ARGS = ["compose", "-f", "deploy/compose.yaml", "-f", "deploy/compose.dev.yaml"];

// The server serves as a login that owns nothing, and migrates as the owner (ADR 0027).
const DEFAULT_DATABASE_URL =
  "postgres://hushfire_app:hushfire-server-local@127.0.0.1:5432/hushfire";
const DEFAULT_MIGRATION_URL = "postgres://hushfire:hushfire-local@127.0.0.1:5432/hushfire";
const DEFAULT_VALKEY_URL = "redis://:hushfire-local@127.0.0.1:6379";
const DEFAULT_CONFIG = resolve(ROOT, "deploy/instance.example.toml");
const SERVER_MODE = (process.env.HUSHFIRE_DEV_SERVER ?? "docker").toLowerCase();
// A development build lets a room's Narrator fill empty seats with simulated players.
const SERVER = ["-p", "hushfire-server", "--features", "simulated-players"];

if (SERVER_MODE !== "docker" && SERVER_MODE !== "native") {
  console.error(`Invalid HUSHFIRE_DEV_SERVER=${SERVER_MODE}; expected "docker" or "native".`);
  process.exit(1);
}

function containerConfigPath(configPath) {
  const rel = relative(ROOT, configPath);
  const insideRoot = rel === "" || (!rel.startsWith("..") && !isAbsolute(rel));
  if (!insideRoot) {
    if (SERVER_MODE === "docker" && process.env.HUSHFIRE_CONFIG) {
      console.error(
        `HUSHFIRE_CONFIG (${configPath}) is outside the repository root and cannot be mounted into server-dev.`,
      );
      process.exit(1);
    }
    return "/src/deploy/instance.example.toml";
  }
  return `/src/${rel.replaceAll("\\", "/")}`;
}

function devEnv() {
  const configPath = resolve(ROOT, process.env.HUSHFIRE_CONFIG ?? DEFAULT_CONFIG);
  return {
    ...process.env,
    DATABASE_URL: process.env.DATABASE_URL ?? DEFAULT_DATABASE_URL,
    DATABASE_MIGRATION_URL: process.env.DATABASE_MIGRATION_URL ?? DEFAULT_MIGRATION_URL,
    VALKEY_URL: process.env.VALKEY_URL ?? DEFAULT_VALKEY_URL,
    HUSHFIRE_CONFIG: configPath,
    HUSHFIRE_CONTAINER_CONFIG: containerConfigPath(configPath),
    HUSHFIRE_INSTANCE_CONFIG: process.env.HUSHFIRE_INSTANCE_CONFIG ?? configPath,
    RUST_LOG: process.env.RUST_LOG ?? "info",
  };
}

function runSync(command, args, env = process.env) {
  const isWinPnpm = process.platform === "win32" && command === "pnpm";
  const result = spawnSync(command, args, {
    cwd: ROOT,
    env,
    stdio: "inherit",
    shell: isWinPnpm,
  });
  if (result.error) {
    throw result.error;
  }
  if (result.status !== 0) {
    process.exit(result.status ?? 1);
  }
}

function db() {
  console.log("Starting local Postgres (persistent volume: db-data), Valkey and LiveKit...");
  runSync("docker", [...COMPOSE_ARGS, "up", "-d", "db", "valkey", "livekit", "--wait"]);
  // A volume made before the server had a login of its own lacks it. This makes it, and does
  // nothing more on a volume that has it.
  runSync("docker", [
    ...COMPOSE_ARGS,
    "exec",
    "-T",
    "db",
    "sh",
    "/docker-entrypoint-initdb.d/10-server-login.sh",
  ]);
}

function seed() {
  db();
  console.log("Applying migrations and development seed data...");
  const env = devEnv();
  if (SERVER_MODE === "native") {
    runSync("cargo", ["run", "--locked", ...SERVER, "--", "seed"], env);
  } else {
    runSync(
      "docker",
      [
        ...COMPOSE_ARGS,
        "run",
        "--rm",
        "--no-deps",
        "server-dev",
        "cargo",
        "run",
        "--locked",
        ...SERVER,
        "--",
        "seed",
      ],
      env,
    );
  }
}

function down() {
  console.log("Stopping local containers (keeping db-data and Cargo cache volumes)...");
  runSync("docker", [...COMPOSE_ARGS, "stop", "db", "valkey", "livekit", "server-dev"]);
}

function reset() {
  console.log("Wiping local Postgres volume (db-data)...");
  runSync("docker", [...COMPOSE_ARGS, "rm", "-s", "-f", "db"]);
  runSync("docker", ["volume", "rm", "-f", "hushfire_db-data"]);
  seed();
}

function prefixStream(stream, prefix, target) {
  let buffer = "";
  stream.setEncoding("utf8");
  stream.on("data", (chunk) => {
    buffer += chunk;
    const lines = buffer.split(/\r?\n/);
    buffer = lines.pop() ?? "";
    for (const line of lines) {
      target.write(`${prefix} ${line}\n`);
    }
  });
  stream.on("end", () => {
    if (buffer.length > 0) {
      target.write(`${prefix} ${buffer}\n`);
    }
  });
}

function killTree(child) {
  if (!child.pid || child.killed) {
    return;
  }
  if (process.platform === "win32") {
    spawnSync("taskkill", ["/pid", String(child.pid), "/t", "/f"], {
      stdio: "ignore",
    });
  } else {
    child.kill("SIGTERM");
  }
}

function up() {
  seed();
  const env = devEnv();
  console.log("");
  console.log("Hushfire local dev:");
  console.log(`  Server mode: ${SERVER_MODE}`);
  console.log("  Web:         http://localhost:5173");
  console.log("  API:         http://localhost:8080");
  console.log("  Postgres:    127.0.0.1:5432 (volume: db-data)");
  console.log("  Valkey:      127.0.0.1:6379");
  console.log("");

  const server =
    SERVER_MODE === "native"
      ? spawn("cargo", ["run", "--locked", ...SERVER], {
          cwd: ROOT,
          env,
          stdio: ["inherit", "pipe", "pipe"],
        })
      : spawn(
          "docker",
          [...COMPOSE_ARGS, "up", "--no-deps", "--abort-on-container-exit", "server-dev"],
          {
            cwd: ROOT,
            env,
            stdio: ["inherit", "pipe", "pipe"],
          },
        );
  prefixStream(server.stdout, "[server]", process.stdout);
  prefixStream(server.stderr, "[server]", process.stderr);

  const web = spawn("pnpm", ["--filter", "@hushfire/web", "dev"], {
    cwd: ROOT,
    env,
    stdio: ["inherit", "pipe", "pipe"],
    shell: process.platform === "win32",
  });
  prefixStream(web.stdout, "[web]", process.stdout);
  prefixStream(web.stderr, "[web]", process.stderr);

  let shuttingDown = false;
  const shutdown = (code = 0) => {
    if (shuttingDown) {
      return;
    }
    shuttingDown = true;
    killTree(web);
    killTree(server);
    if (SERVER_MODE === "docker") {
      spawnSync("docker", [...COMPOSE_ARGS, "stop", "server-dev"], {
        cwd: ROOT,
        stdio: "ignore",
      });
    }
    process.exit(code);
  };

  process.on("SIGINT", () => shutdown(0));
  process.on("SIGTERM", () => shutdown(0));

  for (const [name, child] of [
    ["server", server],
    ["web", web],
  ]) {
    child.on("error", (error) => {
      console.error(`[${name}] failed to start:`, error);
      shutdown(1);
    });
    child.on("exit", (code) => {
      if (!shuttingDown) {
        console.error(`[${name}] exited with code ${code ?? 1}`);
        shutdown(code ?? 1);
      }
    });
  }
}

const command = process.argv[2] ?? "up";
const commands = { up, db, seed, down, reset };
const handler = commands[command];

if (!handler) {
  console.error(`Unknown command: ${command}\nUsage: node scripts/dev.mjs <up|db|seed|down|reset>`);
  process.exit(1);
}

handler();
