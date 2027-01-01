import { describe, expect, it } from "vitest";
import { clockIn, listIn } from "./formats";

describe("lists and numbers in each language", () => {
  const three = ["Ana", "Ben", "Cai"];

  it("joins a list as the language does", () => {
    expect(listIn("en-GB", three, "and")).toBe("Ana, Ben and Cai");
    expect(listIn("en-GB", three, "or")).toBe("Ana, Ben or Cai");
    expect(listIn("en-GB", three, "beside")).toBe("Ana, Ben, Cai");
    expect(listIn("de", three, "and")).toBe("Ana, Ben und Cai");
    expect(listIn("ja", three, "beside")).not.toContain(", ");
  });

  it("counts down in the language's own digits", () => {
    expect(clockIn("en", 65)).toBe("1:05");
    expect(clockIn("en", 0)).toBe("0:00");
    expect(clockIn("en", 6000)).toBe("100:00");
    expect(clockIn("ar-EG", 65)).toBe("١:٠٥");
  });
});
