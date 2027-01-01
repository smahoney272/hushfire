import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { overridableTokens, themeIds } from "@hushfire/ui/tokens";
import { parse as parseToml } from "smol-toml";
import { describe, expect, it } from "vitest";
import { parseInstanceConfig, parseInstanceToml, type InstanceConfig } from "./schema";

const repo = resolve(import.meta.dirname, "../../../..");
/** Fixtures shared with the server, which owns the format: see their README. */
const fixtures = resolve(repo, "crates/hushfire-server/fixtures/instance");
const read = (path: string) => readFileSync(path, "utf8");
const exampleToml = read(resolve(repo, "deploy/instance.example.toml"));
const minimalToml = read(resolve(fixtures, "minimal.toml"));
const publicForm = (name: string) =>
  JSON.parse(read(resolve(fixtures, `${name}.public.json`))) as InstanceConfig;

const withChange = (change: (c: Record<string, any>) => void) => {
  const copy = parseToml(minimalToml) as Record<string, any>;
  change(copy);
  return parseInstanceConfig(copy);
};

const errorsOf = (result: ReturnType<typeof parseInstanceConfig>) =>
  result.ok ? [] : result.errors;

describe("instance config, against the server's shared fixtures", () => {
  it.each([
    ["example", exampleToml],
    ["minimal", minimalToml],
    ["complete", read(resolve(fixtures, "complete.toml"))],
    ["preset", read(resolve(fixtures, "preset.toml"))],
  ])("reads %s exactly as the server serves it", (name, text) => {
    const result = parseInstanceToml(text);
    expect(errorsOf(result)).toEqual([]);
    expect(result.ok && result.config).toEqual(publicForm(name));
  });

  it("takes every section the example tells operators about, those left out by default too", () => {
    const named = [...exampleToml.matchAll(/^(?:# )?\[(\w+)[\w.]*\]$/gm)].map(([, name]) => name!);
    expect(named).toContain("packs");
    const text = [...new Set(named)].map((name) => ({ [name]: {} }));
    const example = parseToml(exampleToml) as Record<string, unknown>;
    const result = parseInstanceConfig(Object.assign({}, ...text, example));
    expect(errorsOf(result)).toEqual([]);
  });

  const invalid = readdirSync(resolve(fixtures, "invalid")).filter((f) => f.endsWith(".toml"));
  it("has invalid fixtures to check", () => expect(invalid.length).toBeGreaterThan(10));
  it.each(invalid)("refuses invalid/%s, as the server does", (file) => {
    expect(errorsOf(parseInstanceToml(read(resolve(fixtures, "invalid", file))))).not.toEqual([]);
  });

  it("lets instances change the same theme tokens the server accepts", () => {
    const complete = publicForm("complete");
    for (const id of themeIds) {
      expect(Object.keys(complete.theme[id]).sort()).toEqual([...overridableTokens].sort());
    }
  });
});

describe("instance config", () => {
  it("never carries server settings into the app", () => {
    const result = parseInstanceToml(read(resolve(fixtures, "complete.toml")));
    expect(result.ok).toBe(true);
    const json = JSON.stringify(result.ok && result.config);
    for (const hidden of ["never-public", "postgres", "public_url", "play.example.org"]) {
      expect(json).not.toContain(hidden);
    }
  });

  it("takes the server's own sections, and keeps nothing of them", () => {
    const more =
      '\n[names]\nblock = ["tapioca"]\n[discord]\nclient_id = "123456789012345678"\n[voice]\nurl = "wss://voice.example.org"\n';
    const result = parseInstanceToml(minimalToml + more);
    expect(errorsOf(result)).toEqual([]);
    expect(JSON.stringify(result)).not.toMatch(/tapioca|123456789012345678/);
  });

  it("requires the source link (AGPL section 13)", () => {
    const errors = errorsOf(withChange((c) => delete c.links.source_code));
    expect(errors).toContain("links.source_code must be a non-empty string");
  });

  it("requires https links", () => {
    const errors = errorsOf(withChange((c) => (c.links.terms = "http://example.org/terms")));
    expect(errors).toContain("links.terms must be an https URL");
  });

  it("reports every problem at once", () => {
    const errors = errorsOf(
      withChange((c) => {
        c.identity.name = "";
        c.theme = { default: "dusk" };
        c.content = { default_locale: "English" };
      }),
    );
    expect(errors).toHaveLength(3);
  });

  it("names the version it reads", () => {
    expect(errorsOf(withChange((c) => (c.version = 2)))).toEqual([
      "version 2 is not supported; this build reads version 1",
    ]);
  });

  it("refuses unknown fields, so typos surface", () => {
    const errors = errorsOf(withChange((c) => (c.attribution = { shwo: "hidden" })));
    expect(errors).toEqual(["attribution.shwo is not a known field"]);
  });

  it("accepts an accent that passes in both themes", () => {
    const result = withChange((c) => {
      c.theme = { night: { ember: "#7FD1AE", "ember-fill": "#7FD1AE" } };
    });
    expect(errorsOf(result)).toEqual([]);
  });

  it("rejects an accent that fails, suggesting a shade that passes", () => {
    const errors = errorsOf(withChange((c) => (c.theme = { day: { ember: "#F0A070" } })));
    expect(errors.find((e) => e.startsWith("theme.day: ember on bg"))).toMatch(
      /needs 4.5:1 .* try #[0-9A-F]{6}$/,
    );
  });

  it("refuses to let an instance change tokens every instance keeps", () => {
    const errors = errorsOf(
      withChange((c) => (c.theme = { night: { "faction-town": "#FF0000" } })),
    );
    expect(errors[0]).toMatch(/faction-town can't be changed/);
  });

  it("keeps the short name short enough for an app icon", () => {
    const errors = errorsOf(withChange((c) => (c.identity.short_name = "A very long name")));
    expect(errors[0]).toMatch(/12 characters/);
  });

  it("reports TOML syntax errors", () => {
    expect(errorsOf(parseInstanceToml("version = ")).at(0)).toMatch(/^not valid TOML/);
  });
});
