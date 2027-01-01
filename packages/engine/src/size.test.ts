import { describe, expect, it } from "vitest";
import { check, DOWNLOAD_LIMIT, measure, OFFLINE_LIMIT } from "./size";

describe("the engine's size", () => {
  it("is fine up to both limits", () => {
    const { says, over } = check({ whole: OFFLINE_LIMIT, download: DOWNLOAD_LIMIT });
    expect(over).toEqual([]);
    expect(says).toBe("The engine is 4,352 KB, a 900 KB download.");
  });

  it("is too much when it can't be kept offline, or takes too long to download", () => {
    expect(check({ whole: OFFLINE_LIMIT + 1, download: 1 }).over).toEqual([
      "It's 4,353 KB, over the 4,352 KB the app can keep offline.",
    ]);
    expect(check({ whole: 1, download: DOWNLOAD_LIMIT + 1 }).over).toEqual([
      "It's a 901 KB download, over the limit of 900 KB.",
    ]);
  });

  it("measures the download compressed", () => {
    const { whole, download } = measure(Buffer.alloc(100_000));
    expect(whole).toBe(100_000);
    expect(download).toBeLessThan(1000);
  });
});
