import { execFile } from "node:child_process";
import { resolve } from "node:path";
import { promisify } from "node:util";

/** Where the browser tests' server listens, for the app and for everything it asks. */
export const api = "127.0.0.1:4174";

/** The browser tests' instance, or another file, such as a copy that names a LiveKit elsewhere. */
export const config = resolve(
  process.env.HUSHFIRE_E2E_CONFIG ?? resolve(import.meta.dirname, "instance.toml"),
);

/** What the server reads its settings from. `playwright.online.config.ts` says how to change them. */
export const serverEnv = {
  HUSHFIRE_CONFIG: config,
  HUSHFIRE_LISTEN: api,
  HUSHFIRE_APP: resolve(import.meta.dirname, "../dist/online"),
  DATABASE_URL:
    process.env.HUSHFIRE_E2E_DATABASE_URL ??
    "postgres://hushfire_app:hushfire-server-local@127.0.0.1:5432/hushfire",
  DATABASE_MIGRATION_URL:
    process.env.HUSHFIRE_E2E_MIGRATION_URL ??
    "postgres://hushfire:hushfire-local@127.0.0.1:5432/hushfire",
  VALKEY_URL: process.env.HUSHFIRE_E2E_VALKEY_URL ?? "redis://:hushfire-local@127.0.0.1:6379",
  // The development LiveKit's, in deploy/compose.dev.yaml.
  LIVEKIT_API_SECRET: "hushfire-local-voice-secret-0123456789",
};

const cargo = ["run", "--quiet", "--locked", "-p", "hushfire-server"];
const features = ["--features", "simulated-players", "--"];

async function run(args: string[]): Promise<string> {
  const built = process.env.HUSHFIRE_E2E_SERVER;
  const { stdout } = await promisify(execFile)(
    built ?? "cargo",
    built ? args : [...cargo, ...features, ...args],
    { env: { ...process.env, ...serverEnv } },
  );
  return stdout;
}

/** A code to set the instance up with, from the server's own command. */
export const setupCode = async () => (await run(["setup-code"])).trim();

/** Gives an account a role in the instance's team, with the server's own command. */
export async function hire(account: string, role: "moderator" | "operator") {
  await run(["team", account, role]);
}
