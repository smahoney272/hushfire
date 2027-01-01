import type { PackWords } from "@hushfire/engine/games";
import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { instance } from "../instance";
import { renderAt } from "../test/render";
import type {
  PackAbout,
  PackReport,
  SpacePack,
  PackRequest,
  PackWaiting,
} from "./generated/protocol";

const about: PackAbout = {
  id: "lantern",
  version: "1.1.0",
  fingerprint: "sha256:console",
  licence: "CC-BY-4.0",
  adapted: { title: "Watch", author: "A. Writer", url: "https://example.org", licence: "MIT" },
  rating: "teen",
  contains: ["horror", "death"],
  games: ["lantern-vigil"],
  scripts: [],
};
const words: PackWords = {
  games: [
    {
      id: "lantern-vigil",
      pack: "lantern",
      title: "setup-vigil",
      narrator: "needed",
      modifiers: [],
      states: [],
      teams: ["keepers"],
      complex: false,
      table: "circle",
      rating: "everyone",
      contains: [],
    },
  ],
  text: { en: "pack-name = Lantern\nsetup-vigil = The Long Vigil" },
};
const sound: PackReport = {
  pack: about,
  words,
  installed: null,
  problems: [],
  pictures: [],
  waits: false,
  trusted: false,
  refused: null,
};

/** A server with these packs installed, that finds this in a file. */
function server(installed: PackAbout[], report: PackReport, refuse?: string) {
  const sent: string[] = [];
  vi.stubGlobal("fetch", (path: string, init: RequestInit = {}) => {
    const { method = "GET", body } = init;
    if (path.endsWith("/words")) return Promise.resolve(Response.json(words));
    if (path.endsWith("/asked")) return Promise.resolve(Response.json([]));
    if (path.endsWith("/publishers")) return Promise.resolve(Response.json([]));
    if (!path.startsWith("/api/console/packs"))
      return Promise.resolve(Response.json({ reason: "signed-out" }, { status: 401 }));
    if (method === "GET") return Promise.resolve(Response.json(installed));
    sent.push(`${method} ${path} ${body instanceof File ? body.name : (body as string)}`);
    if (path.endsWith("/check")) return Promise.resolve(Response.json(report));
    if (refuse) return Promise.resolve(Response.json({ reason: refuse }, { status: 409 }));
    installed = path.endsWith("/remove") ? [] : [about];
    return Promise.resolve(new Response(null, { status: 204 }));
  });
  return sent;
}

const choose = async () => {
  const file = new File(["zip"], "lantern.zip", { type: "application/zip" });
  await userEvent.upload(await screen.findByLabelText("The pack's zip file"), file);
};
const press = (name: string) => userEvent.click(screen.getByRole("button", { name }));

const { accounts } = structuredClone(instance);
beforeEach(() => {
  instance.accounts = { ...accounts, methods: ["passkey"] };
});
afterEach(() => {
  instance.accounts = accounts;
  vi.unstubAllGlobals();
});

describe("adding game packs", () => {
  it("shows what a pack says about itself, and adds it once that's been looked at", async () => {
    const sent = server([], sound);
    const { container } = await renderAt("/console/packs");
    expect(await screen.findByText("You haven't added any.")).toBeVisible();
    await choose();
    expect(await screen.findByRole("heading", { name: "Lantern" })).toHaveFocus();
    for (const fact of ["The Long Vigil", "Teenagers and adults", /Horror.*Death/, /A\. Writer/])
      expect(screen.getByText(fact)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);

    await press("Add Lantern");
    expect(screen.getByRole("alert")).toHaveTextContent("Tick the box");
    expect(sent).toEqual(["POST /api/console/packs/check lantern.zip"]);
    await userEvent.click(screen.getByRole("checkbox"));
    await press("Add Lantern");
    expect(await screen.findByText(/^Lantern is added\./)).toBeVisible();
    expect(sent[1]).toBe("PUT /api/console/packs/sha256%3Aconsole lantern.zip");
    const mine = screen.getByRole("region", { name: "Packs you've added" });
    expect(await within(mine).findByText("The Long Vigil")).toBeVisible();
    expect(screen.queryByRole("checkbox")).toBeNull();
  });

  it("shows an operator a pack's pictures first, with their descriptions", async () => {
    const text = { en: `${words.text.en}\nart-lamp = A lit lamp` };
    const address = "data:image/svg+xml;base64,PHN2Zy8+";
    server([], {
      ...sound,
      words: { ...words, text, pictures: { watcher: "lamp.svg" } },
      pictures: [{ name: "lamp.svg", address }],
    });
    const { container } = await renderAt("/console/packs");
    await choose();
    const pictures = await screen.findByRole("list", { name: "Its pictures" });
    expect(within(pictures).getByText("A lit lamp")).toBeVisible();
    expect(pictures.querySelector("img")).toHaveAttribute("src", address);
    expect(await axeViolations(container)).toEqual([]);
  });

  it("lets an operator read a pack's scripts first", async () => {
    const scripts = [{ name: "longest-row", source: "max(row, 1)" }];
    server([], { ...sound, pack: { ...about, scripts } });
    const { container } = await renderAt("/console/packs");
    await choose();
    await userEvent.click(await screen.findByText("longest-row"));
    expect(screen.getByText("max(row, 1)")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says what's wrong with one, and where, and doesn't offer to add it", async () => {
    server([], {
      pack: null,
      words: null,
      installed: null,
      waits: false,
      trusted: false,
      refused: { why: "broken" },
      pictures: [],
      problems: [{ stops: true, file: "roles/shade.yaml", line: 3, says: "no team `shaeds`" }],
    });
    const { container } = await renderAt("/console/packs");
    await choose();
    expect(await screen.findByRole("alert")).toHaveTextContent("has mistakes in it");
    const problems = screen.getByRole("list", { name: "What to fix" });
    expect(problems).toHaveTextContent("roles/shade.yaml, line 3");
    expect(within(problems).getByText("no team `shaeds`")).toHaveAttribute("lang", "en");
    expect(screen.queryByRole("button", { name: /^Add/ })).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says why one that works can't be added here", async () => {
    server([about], {
      ...sound,
      installed: "1.0.0",
      refused: { why: "understated", needed: "major", because: ["role shade changed"] },
    });
    await renderAt("/console/packs");
    await choose();
    expect(await screen.findByRole("alert")).toHaveTextContent("as a major release");
    expect(screen.getByText("role shade changed")).toBeVisible();
    expect(screen.getByText(/takes the place of version 1\.0\.0/)).toBeVisible();
    expect(screen.queryByRole("checkbox")).toBeNull();
  });

  it("says when the server wouldn't add it", async () => {
    server([], sound, "pack-changed");
    await renderAt("/console/packs");
    await choose();
    await userEvent.click(await screen.findByRole("checkbox"));
    await press("Add Lantern");
    expect(await screen.findByRole("alert")).toHaveTextContent("isn't the pack that was checked");
  });

  it("removes one only once it's said what that means", async () => {
    const sent = server([about], sound);
    await renderAt("/console/packs");
    await userEvent.click(await screen.findByRole("button", { name: "Remove Lantern" }));
    expect(screen.getByText(/Games being played carry on/)).toBeVisible();
    await press("Keep it");
    expect(sent).toEqual([]);
    await press("Remove Lantern");
    await press("Yes, remove Lantern");
    expect(await screen.findByText("Lantern is removed.")).toBeVisible();
    expect(sent).toEqual(['POST /api/console/packs/remove {"pack":"lantern"}']);
    expect(screen.getByRole("heading", { name: "Packs you've added" })).toHaveFocus();
  });
});

describe("adding game packs to a space", () => {
  it("says they're for that one, and which words its author has to change", async () => {
    const sent: string[] = [];
    const refused = { why: "words", texts: ["The tapioca watch"] } as const;
    vi.stubGlobal("fetch", (path: string, { method = "GET" }: RequestInit = {}) => {
      sent.push(`${method} ${path}`);
      return Promise.resolve(Response.json(method === "GET" ? [] : { ...sound, refused }));
    });
    const { container } = await renderAt("/spaces/owls/packs");
    expect(await screen.findByText("The space has none of its own.")).toBeVisible();
    await choose();
    expect(await screen.findByRole("alert")).toHaveTextContent("words that aren't allowed here");
    expect(screen.getByText("The tapioca watch")).toBeVisible();
    expect(screen.queryByRole("checkbox")).toBeNull();
    expect(sent).toContain("GET /api/spaces/owls/packs");
    expect(sent).toContain("POST /api/spaces/owls/packs/check");
    expect(await axeViolations(container)).toEqual([]);
  });

  it("isn't for just anyone in it", async () => {
    vi.stubGlobal("fetch", () =>
      Promise.resolve(Response.json({ reason: "not-allowed" }, { status: 403 })),
    );
    await renderAt("/spaces/owls/packs");
    expect(await screen.findByRole("alert")).toHaveTextContent("You can't do that here.");
    expect(screen.queryByLabelText("The pack's zip file")).toBeNull();
  });
});

describe("trusted publishers", () => {
  it("are listed for an operator, who can trust another or stop", async () => {
    let trusted = [{ account: "id-ana", address: null as string | null }];
    const sent: unknown[] = [];
    vi.stubGlobal("fetch", (path: string, { body }: RequestInit = {}) => {
      if (!path.endsWith("/publishers")) return Promise.resolve(Response.json([]));
      if (!body) return Promise.resolve(Response.json(trusted));
      const change = JSON.parse(body as string) as { who: string; trusted: boolean };
      sent.push(change);
      if (change.who === "nobody")
        return Promise.resolve(Response.json({ reason: "no-account" }, { status: 404 }));
      trusted = change.trusted ? [...trusted, { account: "id-bo", address: change.who }] : [];
      return Promise.resolve(new Response(null, { status: 204 }));
    });
    const { container } = await renderAt("/console/packs");
    expect(await screen.findByText("No email address. Account id-ana")).toBeVisible();
    const who = screen.getByLabelText("Their email address or account id");
    await press("Trust them");
    expect(who).toHaveAccessibleDescription(/Say who/);
    await userEvent.type(who, "nobody");
    await press("Trust them");
    expect(await screen.findByText(/^Nobody here has that/)).toBeVisible();
    await userEvent.clear(who);
    await userEvent.type(who, "bo@example.org");
    await press("Trust them");
    expect(await screen.findByText(/^Packs from bo@example.org don't wait/)).toBeVisible();
    expect(screen.getByText(/^Account id-bo/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await press("Stop trusting bo@example.org");
    expect(await screen.findByText("You haven't trusted anyone yet.")).toBeVisible();
    expect(screen.getByRole("heading", { name: "Trusted publishers" })).toHaveFocus();
    expect(sent.slice(1)).toEqual([
      { who: "bo@example.org", trusted: true },
      { who: "id-bo", trusted: false },
    ]);
  });

  it("offer a space's pack to everyone themselves", async () => {
    let has: SpacePack[] = [{ ...about, trusted: true, asked: null }];
    vi.stubGlobal("fetch", (path: string) => {
      if (path.endsWith("/words")) return Promise.resolve(Response.json(words));
      if (path.endsWith("/requests")) return Promise.resolve(Response.json([]));
      if (!path.endsWith("/ask")) return Promise.resolve(Response.json(has));
      has = [];
      return Promise.resolve(new Response(null, { status: 204 }));
    });
    const { container } = await renderAt("/spaces/owls/packs");
    expect(await screen.findByText(/as soon as you offer it/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(await screen.findByRole("button", { name: "Offer Lantern to everyone" }));
    expect(await screen.findByText("Lantern is offered to everyone now.")).toBeVisible();
    expect(screen.getByRole("heading", { name: "Packs you've added" })).toHaveFocus();
  });
});

const waiting: PackWaiting = {
  space: "s1",
  space_name: "Night Owls",
  everyone: true,
  asked: 1_798_000_000,
  report: sound,
};

/** A server where Night Owls has asked, which takes any answer. */
const asking = (waits: PackWaiting = waiting) => {
  const answers: unknown[] = [];
  vi.stubGlobal("fetch", (path: string, { method = "GET", body }: RequestInit = {}) => {
    if (path.endsWith("/words")) return Promise.resolve(Response.json(words));
    if (path.endsWith("/publishers")) return Promise.resolve(Response.json([]));
    if (!path.endsWith("/asked"))
      return Promise.resolve(Response.json(answers.length > 0 ? [about] : []));
    if (method === "GET") return Promise.resolve(Response.json(answers.length ? [] : [waits]));
    answers.push(JSON.parse(body as string));
    return Promise.resolve(new Response(null, { status: 204 }));
  });
  return answers;
};
const title = "Packs waiting for your answer";

describe("offering a space's pack to everyone", () => {
  it("lets an operator look at it first, and then offer it", async () => {
    const answers = asking();
    const { container } = await renderAt("/console/packs");
    const queue = await screen.findByRole("region", { name: title });
    expect(within(queue).getByText(/Night Owls asked for everyone to have this/)).toBeVisible();
    expect(within(queue).getByText("The Long Vigil")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await press("Offer Lantern to everyone");
    expect(screen.getByRole("alert")).toHaveTextContent("Tick the box");
    await userEvent.click(screen.getByRole("checkbox"));
    await press("Offer Lantern to everyone");
    expect(await screen.findByText("Lantern is offered to everyone now.")).toBeVisible();
    expect(screen.getByRole("heading", { name: title })).toHaveFocus();
    expect(answers).toEqual([
      { space: "s1", fingerprint: "sha256:console", everyone: true, refuse: null },
    ]);
    const mine = await screen.findByRole("region", { name: "Packs you've added" });
    expect(await within(mine).findByText("The Long Vigil")).toBeVisible();
  });

  it("tells them why not", async () => {
    const answers = asking();
    const { container } = await renderAt("/console/packs");
    await screen.findByRole("region", { name: title });
    await press("Say no to Lantern");
    await userEvent.type(screen.getByLabelText("Why not"), "Too scary.");
    expect(await axeViolations(container)).toEqual([]);
    await press("Tell them");
    expect(await screen.findByText("They've been told why not.")).toBeVisible();
    expect(answers).toEqual([
      { space: "s1", fingerprint: "sha256:console", everyone: true, refuse: "Too scary." },
    ]);
  });

  it("is asked for by those who run the space, who see how it's going", async () => {
    let asked: SpacePack["asked"] = { at: "refused", because: "Too scary." };
    const sent: unknown[] = [];
    vi.stubGlobal("fetch", (path: string, { body }: RequestInit = {}) => {
      if (path.endsWith("/words")) return Promise.resolve(Response.json(words));
      if (path.endsWith("/requests")) return Promise.resolve(Response.json([]));
      if (!path.endsWith("/ask"))
        return Promise.resolve(
          Response.json([{ ...about, trusted: false, asked } satisfies SpacePack]),
        );
      sent.push(JSON.parse(body as string));
      asked = { at: "waiting" };
      return Promise.resolve(new Response(null, { status: 204 }));
    });
    const { container } = await renderAt("/spaces/owls/packs");
    expect(await screen.findByText(/They said: Too scary\./)).toBeVisible();
    await userEvent.click(
      await screen.findByRole("button", { name: "Ask for everyone to have Lantern" }),
    );
    expect(await screen.findByText(/^You've asked for everyone here to have this/)).toBeVisible();
    expect(sent).toEqual([{ pack: "lantern", ask: true }]);
    expect(screen.getByRole("button", { name: /^Stop asking/ })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });
});

describe("a pack with scripts, for a space", () => {
  const pack = { ...about, scripts: [{ name: "longest-row", source: "max(row, 1)" }] };
  const report: PackReport = { ...sound, pack, waits: true };

  it("is asked for, and can be given up on", async () => {
    let wanted: PackRequest[] = [];
    const sent: string[] = [];
    vi.stubGlobal("fetch", (path: string, { method = "GET", body }: RequestInit = {}) => {
      const done = (status: number) => Promise.resolve(new Response(null, { status }));
      if (method === "GET")
        return Promise.resolve(Response.json(path.endsWith("/requests") ? wanted : []));
      if (path.endsWith("/check")) return Promise.resolve(Response.json(report));
      sent.push(`${method} ${path}`);
      wanted = method === "PUT" ? [{ report, asked: { at: "waiting" } }] : [];
      if (method === "POST") expect(JSON.parse(body as string)).toEqual({ pack: "lantern" });
      return done(method === "PUT" ? 202 : 204);
    });
    const { container } = await renderAt("/spaces/owls/packs");
    await choose();
    expect(await screen.findByText(/^It has scripts, so the people who run/)).toBeVisible();
    await userEvent.click(screen.getByRole("checkbox"));
    await press("Ask for Lantern");
    expect(await screen.findByText(/^You've asked for Lantern\./)).toBeVisible();
    const list = await screen.findByRole("region", { name: "Packs you've asked for" });
    expect(within(list).getByText(/^Version 1\.1\.0 is waiting/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await press("Stop asking for Lantern");
    expect(await screen.findByText("You aren't asking for Lantern any more.")).toBeVisible();
    expect(within(list).getByRole("heading", { level: 2 })).toHaveFocus();
    expect(sent).toEqual([
      "PUT /api/spaces/owls/packs/sha256%3Aconsole",
      "POST /api/spaces/owls/packs/requests",
    ]);
  });

  it("says what an operator said", async () => {
    const asked: PackRequest["asked"] = { at: "refused", because: "It never ends." };
    vi.stubGlobal("fetch", (path: string) =>
      Promise.resolve(Response.json(path.endsWith("/requests") ? [{ report, asked }] : [])),
    );
    await renderAt("/spaces/owls/packs");
    expect(await screen.findByText(/said no to version 1\.1\.0\. .*It never ends\./)).toBeVisible();
    expect(screen.getByRole("button", { name: "Clear this answer about Lantern" })).toBeVisible();
  });

  it("is read by an operator, who adds it for them alone", async () => {
    const answers = asking({ ...waiting, everyone: false, report: { ...report, waits: false } });
    await renderAt("/console/packs");
    const queue = await screen.findByRole("region", { name: title });
    expect(within(queue).getByText(/read them before you agree/)).toBeVisible();
    await userEvent.click(within(queue).getByText("longest-row"));
    expect(within(queue).getByText("max(row, 1)")).toBeVisible();
    await userEvent.click(within(queue).getByRole("checkbox"));
    await press("Add Lantern for Night Owls");
    expect(await screen.findByText("Lantern is added for those who asked.")).toBeVisible();
    expect(answers).toEqual([
      { space: "s1", fingerprint: "sha256:console", everyone: false, refuse: null },
    ]);
  });
});
