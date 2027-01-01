/// <reference types="vitest/config" />
import { readFileSync } from "node:fs";
import { readFile, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { promisify } from "node:util";
import { brotliCompress, gzip } from "node:zlib";
import react from "@vitejs/plugin-react";
import { parse as parseToml } from "smol-toml";
import { defineConfig, type Plugin, type ProxyOptions } from "vite";
import { VitePWA } from "vite-plugin-pwa";
import { readCopy } from "./src/i18n/copy.ts";
import { brandPage, manifestOf } from "./src/instance/page.ts";
import { parseInstanceToml } from "./src/instance/schema.ts";
import { OFFLINE_LIMIT } from "@hushfire/engine/size";

/**
 * Reads the instance file named by HUSHFIRE_INSTANCE_CONFIG (relative to this folder), or the
 * example the server ships with, and stops the build if it is invalid. It is the same TOML file
 * the server reads; only its public sections reach the bundle.
 */
const instancePath = resolve(
  import.meta.dirname,
  process.env.HUSHFIRE_INSTANCE_CONFIG ?? "../../deploy/instance.example.toml",
);

function loadInstance() {
  const path = instancePath;
  const result = parseInstanceToml(readFileSync(path, "utf8"));
  if (!result.ok) {
    throw new Error(`Invalid instance config ${path}:\n  ${result.errors.join("\n  ")}`);
  }
  const beside = (file: string) => readFileSync(resolve(dirname(path), file), "utf8");
  return { instance: result.config, copy: readCopy(result.copy, beside) };
}

const { instance, copy } = loadInstance();
const apiTarget = process.env.HUSHFIRE_API_URL ?? "http://127.0.0.1:8080";

/**
 * The server only takes account requests from its own address, `server.public_url` (ADR 0026). In
 * development the app is served from Vite's address instead, so requests the proxy passes on from
 * a page on this machine say they come from the server's address. Only the development and
 * preview servers do this, never a real instance.
 */
function serverPublicUrl(): string | undefined {
  try {
    const file = parseToml(readFileSync(instancePath, "utf8")) as {
      server?: { public_url?: unknown };
    };
    const url = file.server?.public_url;
    return typeof url === "string" ? new URL(url).href : undefined;
  } catch {
    return undefined;
  }
}
const publicUrl = serverPublicUrl();
const origin = publicUrl && new URL(publicUrl).origin;
const isLocal = (value: string) => {
  try {
    const host = new URL(value).hostname;
    return host === "localhost" || host === "127.0.0.1" || host.endsWith(".localhost");
  } catch {
    return false;
  }
};
const api: ProxyOptions = {
  target: apiTarget,
  changeOrigin: true,
  configure: (proxy) => {
    proxy.on("proxyReq", (request) => {
      const from = request.getHeader("origin");
      if (origin && typeof from === "string" && isLocal(from)) request.setHeader("origin", origin);
    });
  },
};

/** Leaves a smaller copy of each part of the app beside it, which the server sends instead. */
const compressed: Plugin = {
  name: "hushfire-compressed",
  apply: "build",
  async writeBundle({ dir }, bundle) {
    const large = Object.keys(bundle).filter((file) => /^assets\/.*\.(js|css|wasm)$/.test(file));
    await Promise.all(
      large.map(async (file) => {
        const path = resolve(dir ?? "dist", file);
        const whole = await readFile(path);
        await Promise.all([
          promisify(brotliCompress)(whole).then((small) => writeFile(`${path}.br`, small)),
          promisify(gzip)(whole, { level: 9 }).then((small) => writeFile(`${path}.gz`, small)),
        ]);
      }),
    );
  },
};

/**
 * `vite build` makes an app for one instance. `vite build --mode release` makes one for any, which the server
 * brands as it serves it (docs/adr/0172-serving-the-app.md).
 */
export default defineConfig(({ mode }) => {
  const release = mode === "release";
  return {
    define: {
      __HUSHFIRE_INSTANCE__: release ? "null" : JSON.stringify(instance),
      __HUSHFIRE_COPY__: release ? "null" : JSON.stringify(copy),
    },
    server: {
      proxy: {
        "/api": api,
        "/health": { target: apiTarget, changeOrigin: true },
        "/rooms": { target: apiTarget, ws: true, changeOrigin: true },
      },
    },
    plugins: [
      react(),
      {
        name: "hushfire-instance-html",
        // A release keeps its slots, for the server to fill.
        transformIndexHtml: (html) => (release ? html : brandPage(html, instance, publicUrl)),
      },
      release && compressed,
      VitePWA({
        // A new version waits until it's asked for, or until the app next opens. See UpdateNotice.
        registerType: "prompt",
        includeAssets: [instance.icons.favicon].filter((icon) => !icon.startsWith("https://")),
        manifest: manifestOf(instance),
        workbox: {
          globPatterns: ["**/*.{js,css,html,svg,woff2,wasm}"],
          // Voice needs a connection, so it's fetched when someone first joins it, and so is blurring a camera.
          globIgnores: ["**/livekit-client*", "**/vision_*", "**/blur-*"],
          // The rules engine, so the in-person board works offline from the first visit.
          maximumFileSizeToCacheInBytes: OFFLINE_LIMIT,
          navigateFallback: "/index.html",
        },
      }),
    ],
    test: {
      environment: "jsdom",
      globals: true,
      setupFiles: ["./vitest.setup.ts"],
      // Says when the WebAssembly engine is missing or older than the Rust.
      globalSetup: ["../../packages/engine/vitest.global-setup.mjs"],
      alias: {
        "virtual:pwa-register/react": resolve(import.meta.dirname, "src/test/pwa-register.ts"),
      },
      include: ["src/**/*.test.{ts,tsx}"],
      // One for every core crowds them, so the longest tests near their time limit and the whole run takes longer.
      maxWorkers: "50%",
    },
  };
});
