import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { describe, expect, it } from "vitest";

const require = createRequire(import.meta.url);

describe("what blurs a camera", () => {
  // From its version 1, the library sends Google what it's used for. Nobody has agreed to that (ADR 0161).
  it("has nowhere else to send anything", async () => {
    const library = require
      .resolve("@mediapipe/tasks-vision")
      .replace(/vision_bundle\.cjs$/, "vision_bundle.mjs");
    const text = await readFile(library, "utf8");
    expect(text).toContain("ImageSegmenter");
    expect(text).not.toMatch(/https?:\/\//);
  });
});
