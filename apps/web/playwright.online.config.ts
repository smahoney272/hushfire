import { availableParallelism } from "node:os";
import { defineConfig, devices } from "@playwright/test";
import { api, serverEnv } from "./e2e-online/server.ts";
import base from "./playwright.config.ts";

/**
 * Online rooms, with the real server, a real Postgres and a real Valkey. Give their addresses in
 * HUSHFIRE_E2E_DATABASE_URL (the server's own login), HUSHFIRE_E2E_MIGRATION_URL (the owner of
 * the tables) and HUSHFIRE_E2E_VALKEY_URL, or start the development ones with `pnpm dev:db`. For a LiveKit
 * elsewhere, name a copy of the instance file that has its address in HUSHFIRE_E2E_CONFIG.
 */
export default defineConfig({
  ...base,
  testDir: "e2e-online",
  timeout: 90_000,
  // Many of these open six browsers at once. One worker for every two processors, the usual, took 17 GB on a
  // computer with 22, and ran it out of memory.
  workers: Math.min(6, Math.ceil(availableParallelism() / 2)),
  // A new instance is closed, so the first test opens it for the rest. The console's changes the
  // settings everyone else plays under, so it runs alone and puts them back.
  projects: [
    { name: "first-start", testMatch: "first-start.spec.ts", use: devices["Desktop Chrome"] },
    {
      name: "console",
      testMatch: "console.spec.ts",
      use: devices["Desktop Chrome"],
      dependencies: ["first-start"],
    },
    {
      name: "chromium",
      testIgnore: ["first-start.spec.ts", "console.spec.ts"],
      use: devices["Desktop Chrome"],
      dependencies: ["console"],
    },
  ],
  use: { ...base.use, baseURL: `http://${api.replace("127.0.0.1", "localhost")}` },
  webServer: {
    // The app as it's released, served by the server as on an instance. The server is a development build, so a
    // room's seats can be filled with simulated players.
    // `pnpm check` passes the one its Rust tests already built in HUSHFIRE_E2E_SERVER, which
    // saves building the server a second time with other features.
    command: `pnpm exec vite build --mode release --outDir dist/online && ${
      process.env.HUSHFIRE_E2E_SERVER
        ? JSON.stringify(process.env.HUSHFIRE_E2E_SERVER)
        : "cargo run --locked -p hushfire-server --features simulated-players"
    }`,
    url: `http://${api}/health/ready`,
    env: serverEnv,
    reuseExistingServer: !process.env.CI,
    timeout: 900_000,
  },
});
