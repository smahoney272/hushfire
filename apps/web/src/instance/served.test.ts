import { describe, expect, it } from "vitest";
import { safeLink } from "./served";

describe("safeLink", () => {
  it("keeps https, http, and mailto URLs", () => {
    expect(safeLink("https://github.com/smahoney272/hushfire")).toBe(
      "https://github.com/smahoney272/hushfire",
    );
    expect(safeLink("http://localhost:8080/terms")).toBe("http://localhost:8080/terms");
    expect(safeLink("mailto:hello@example.com")).toBe("mailto:hello@example.com");
  });

  it("drops unsafe or malformed URLs", () => {
    expect(safeLink(undefined)).toBeUndefined();
    expect(safeLink("")).toBeUndefined();
    expect(safeLink("javascript:alert(1)")).toBeUndefined();
    expect(safeLink("data:text/html,<script>alert(1)</script>")).toBeUndefined();
    expect(safeLink("not a url")).toBeUndefined();
  });
});
