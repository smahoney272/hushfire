import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { previewTags } from "./preview";
import { parseInstanceToml, type InstanceConfig } from "./schema";

const repo = resolve(import.meta.dirname, "../../../..");
const fixtures = resolve(repo, "crates/hushfire-server/fixtures/instance");
const config = (name: string): InstanceConfig => {
  const result = parseInstanceToml(readFileSync(resolve(fixtures, `${name}.toml`), "utf8"));
  if (!result.ok) throw new Error(result.errors.join("\n"));
  return result.config;
};

/** The content of each `<meta>` tag, by its property or name. */
const meta = (html: string): Record<string, string | undefined> =>
  Object.fromEntries(
    [...html.matchAll(/<meta (?:property|name)="([^"]+)" content="([^"]*)" \/>/g)].map(
      (m): [string, string] => [m[1] ?? "", m[2] ?? ""],
    ),
  );

describe("link previews", () => {
  it("say what the instance is, from its branding", () => {
    const tags = meta(previewTags(config("minimal"), "https://play.example.org"));
    expect(tags).toEqual({
      "og:type": "website",
      "og:site_name": "Lantern Club",
      "og:title": "Lantern Club",
      "og:description": "Games night at the Lantern.",
      "og:url": "https://play.example.org/",
      "twitter:card": "summary",
    });
  });

  it("show the instance's picture, as a full address, with a large card", () => {
    const tags = meta(previewTags(config("complete"), "https://play.example.org"));
    expect(tags["og:image"]).toBe("https://play.example.org/brand/lantern-preview.png");
    expect(tags["twitter:card"]).toBe("summary_large_image");
  });

  it("keep a picture that is already a full https address", () => {
    const instance = config("complete");
    instance.icons.social_preview = "https://cdn.example.org/preview.png";
    const tags = meta(previewTags(instance, "https://play.example.org"));
    expect(tags["og:image"]).toBe("https://cdn.example.org/preview.png");
  });

  it("leave out what needs the instance's address when it isn't known", () => {
    const tags = meta(previewTags(config("complete"), undefined));
    expect(tags["og:url"]).toBeUndefined();
    expect(tags["og:image"]).toBeUndefined();
    expect(tags["twitter:card"]).toBe("summary");
    expect(tags["og:title"]).toBe("The Lantern Club");
  });

  it("escape the instance's words", () => {
    const instance = config("minimal");
    instance.identity.name = `Ana's "games" <night> & more`;
    const html = previewTags(instance, "https://play.example.org");
    expect(html).toContain("Ana&#39;s &#34;games&#34; &#60;night&#62; &#38; more");
    expect(html).not.toContain("<night>");
  });
});
