import { describe, expect, it } from "vitest";
import { anything, chosen, wantedIn } from "./choices";

describe("what someone chose", () => {
  it("is looked for at any time, or in one month of the calendar", () => {
    expect(wantedIn(anything)).toMatchObject({ from: null, until: null });
    expect(wantedIn({ ...anything, when: "weekend" }, "2026-12")).toMatchObject({
      when: "weekend",
      from: new Date(2026, 11, 1).getTime() / 1000,
      until: new Date(2027, 0, 1).getTime() / 1000,
    });
  });

  it("is something once it leaves any games out", () => {
    expect(chosen(anything)).toBe(false);
    expect(chosen({ ...anything, comforts: ["captions"] })).toBe(true);
  });
});
