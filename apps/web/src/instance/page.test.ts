import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { hearthlight, themeIds } from "@hushfire/ui/tokens";
import { afterEach, describe, expect, it } from "vitest";
import { brandPage, manifestOf } from "./page";
import { parseInstanceToml } from "./schema";
import { dataId, served } from "./served";

const repo = resolve(import.meta.dirname, "../../../..");
const server = resolve(repo, "crates/hushfire-server");
const read = (path: string) => readFileSync(resolve(server, path), "utf8");

const complete = () => {
  const result = parseInstanceToml(read("fixtures/instance/complete.toml"));
  if (!result.ok) throw new Error(result.errors.join("\n"));
  return result.config;
};

describe("the app's page", () => {
  it("is branded as the server brands a release", async () => {
    const html = readFileSync(resolve(repo, "apps/web/index.html"), "utf8");
    const page = brandPage(html, complete(), "https://play.example.org/club");
    await expect(page).toMatchFileSnapshot(resolve(server, "fixtures/webapp/branded.html"));
    expect(page).not.toContain("%INSTANCE_");
  });

  it("has the manifest the server gives a release", async () => {
    const manifest = `${JSON.stringify(manifestOf(complete()), null, 2)}\n`;
    await expect(manifest).toMatchFileSnapshot(resolve(server, "fixtures/webapp/manifest.json"));
  });

  it("leaves a name with a slot's name in it as it is", () => {
    const instance = complete();
    instance.identity.name = "%INSTANCE_LOCALE%";
    expect(brandPage("%INSTANCE_NAME% %INSTANCE_OTHER%", instance, undefined)).toBe(
      "%INSTANCE_LOCALE% %INSTANCE_OTHER%",
    );
  });

  it("has the colours the server checks an instance's against", () => {
    const known = JSON.parse(read("src/config/hearthlight.json")) as Record<string, object>;
    expect(Object.keys(known).sort()).toEqual([...themeIds].sort());
    for (const id of themeIds) expect(hearthlight[id].colors).toMatchObject(known[id] ?? {});
  });
});

describe("what the server put in the page", () => {
  afterEach(() => document.getElementById(dataId)?.remove());

  it("is read from it", () => {
    const element = document.createElement("script");
    element.type = "application/json";
    element.id = dataId;
    const data = { instance: complete(), copy: { en: "narrator = Host" } };
    element.textContent = JSON.stringify(data);
    document.head.append(element);
    expect(served()).toEqual(data);
  });

  it("is needed: a release nobody served says so", () => {
    expect(() => served()).toThrow("has to be served by its server");
  });
});
