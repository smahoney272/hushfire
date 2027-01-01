// The engine's tests: they start by checking that pkg/ is built and current.
import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    globalSetup: ["./vitest.global-setup.mjs"],
  },
});
