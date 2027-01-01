import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { parseCopy, readCopy } from "./copy";

/** Fixtures shared with the server, which refuses the same files. */
const invalid = resolve(
  import.meta.dirname,
  "../../../../crates/hushfire-server/fixtures/instance/copy/invalid",
);

describe("an instance's own words", () => {
  const files = readdirSync(invalid);
  it("has invalid files to check", () => expect(files.length).toBeGreaterThan(10));
  it.each(files)("refuses %s, as the server does", (file) => {
    expect(parseCopy(readFileSync(resolve(invalid, file), "utf8")).ok).toBe(false);
  });

  it("puts lines together, and works with Windows line endings", () => {
    const words = "# A note\r\nwelcome-text =\r\n    Come in,\r\n    to { $instance }.\r\n";
    const messages = { "home.lead": "Come in, to {{instance}}." };
    expect(parseCopy(words)).toEqual({ ok: true, messages });
    expect(parseCopy("")).toEqual({ ok: true, messages: {} });
  });

  it("says which file and message a build stopped for", () => {
    const read = () => "footer-source = Code";
    expect(() => readCopy({ en: "copy.en.ftl" }, read)).toThrow(
      /Invalid copy\.en\.ftl:\n {2}footer-source can't be changed; instances may set welcome-label/,
    );
  });
});
