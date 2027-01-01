import { axeViolations } from "@hushfire/ui/testing";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { instance } from "../instance";
import type { SafetySettings } from "../safety/generated/protocol";
import { renderAt } from "../test/render";
import type { SetupChoices, SetupProgress } from "./generated/protocol";

const file: SafetySettings = {
  minimum_age: 16,
  audiences: ["mixed"],
  direct_messages: "members",
  friend_requests: "everyone",
  minors_and_adults: "off",
  minors_and_strangers: "off",
  minors_suggested: "off",
  minor_profiles: "members",
  private_voice: "not-across-ages",
  voice_wait: 24,
  video: "adults-only-rooms",
  photos: "everywhere",
  names: "standard",
  minor_links: "off",
  minor_paid: "allowed",
  minors_broadcast: "off",
  minor_histories: "off",
  protective_hold: "on",
  teens_only_staff: "vetted",
};
const choices: SetupChoices = {
  version: 1,
  now: file,
  presets: [
    { preset: "flagship", settings: { ...file, minimum_age: 13 }, loosens: ["minimum_age"] },
    { preset: "adults-only", settings: { ...file, minimum_age: 18 }, loosens: [] },
    { preset: "strict-for-minors", settings: file, loosens: [] },
  ],
};
const account = {
  id: "a1",
  age_band: "18+",
  age_asked: null,
  country: null,
  methods: [],
  recovery_codes_left: 10,
  team: null,
  unseen: 0,
  profile: { name: null, pronouns: null, pronouns_for: "everyone", picture: null },
  photo: null,
  ban: null,
  hold: null,
};

/** A server whose answers a test changes as it goes, and what it was sent. */
function server(progress: SetupProgress) {
  const now = {
    progress,
    account: undefined as object | undefined,
    refuse: {} as Record<string, string>,
  };
  const sent: { path: string; body: unknown }[] = [];
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    const reply = (body: unknown, status = 200) =>
      Promise.resolve(
        body === null ? new Response(null, { status: 204 }) : Response.json(body, { status }),
      );
    if (init?.method === "POST") {
      sent.push({ path, body: JSON.parse(init.body as string) });
      const reason = now.refuse[path];
      if (reason) return reply({ reason }, 400);
      if (path === "/api/setup/code") now.progress = { ...now.progress, code_given: true };
      if (path === "/api/setup/operator") now.progress = { ...now.progress, operator: true };
      if (path === "/api/setup/finish") now.progress = { ...now.progress, open: true };
      return reply(null);
    }
    if (path === "/api/setup") return reply(now.progress);
    if (path === "/api/setup/choices") return reply(choices);
    if (path === "/api/account" && now.account) return reply(now.account);
    return reply({ reason: "signed-out" }, 401);
  });
  return { now, sent };
}

const closed: SetupProgress = { open: false, code_given: false, operator: false };
const press = (name: string) => userEvent.click(screen.getByRole("button", { name }));
const heading = (name: string | RegExp) => screen.findByRole("heading", { level: 1, name });

const { accounts, identity } = structuredClone(instance);
beforeEach(() => {
  instance.accounts = { ...accounts, methods: ["email", "passkey"] };
});
afterEach(() => {
  instance.accounts = accounts;
  Object.assign(instance.identity, identity);
  vi.unstubAllGlobals();
});

describe("a site that isn't open yet", () => {
  it("says so on every page until it is", async () => {
    const { now } = server(closed);
    const { container } = await renderAt("/");
    expect(await screen.findByText(/isn't open yet/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("link", { name: "Set it up" }));
    await heading("Set up this site");
    expect(screen.queryByRole("link", { name: "Set it up" })).toBeNull();
    now.progress = { ...closed, open: true };
    await userEvent.click(screen.getByRole("link", { name: "Settings" }));
    await heading("Settings");
    await waitFor(() => expect(screen.queryByText(/isn't open yet/)).toBeNull());
  });

  it("says nothing when the server can't be asked, or there are no accounts", async () => {
    vi.stubGlobal("fetch", () => Promise.reject(new Error("offline")));
    const first = await renderAt("/");
    await heading("Pull up a chair");
    expect(screen.queryByText(/isn't open yet/)).toBeNull();
    first.unmount();
    instance.accounts.methods = [];
    server(closed);
    await renderAt("/");
    await heading("Pull up a chair");
    expect(screen.queryByText(/isn't open yet/)).toBeNull();
  });
});

describe("setting it up", () => {
  it("asks for the code, then an account", async () => {
    const { now, sent } = server(closed);
    const { container } = await renderAt("/setup");
    const code = await screen.findByLabelText("Setup code");
    expect(await axeViolations(container)).toEqual([]);
    now.refuse["/api/setup/code"] = "wrong-code";
    await userEvent.type(code, "nope");
    await press("Continue");
    expect(await screen.findByRole("alert")).toHaveTextContent(/That code doesn't work/);
    expect(code).toHaveAccessibleDescription(/That code doesn't work/);
    now.refuse = {};
    await userEvent.clear(code);
    await userEvent.type(code, "ABCD-EFGH-JKMN-PQRS");
    await press("Continue");
    await waitFor(async () => expect(await heading("Your account")).toHaveFocus());
    expect(sent.at(-1)!.body).toEqual({ code: "ABCD-EFGH-JKMN-PQRS" });
    expect(await axeViolations(container)).toEqual([]);
    await press("Make an account or sign in");
    expect(await heading("Sign in")).toBeVisible();
  });

  it("makes the signed-in account an operator, who opens it as it is", async () => {
    const { now, sent } = server({ ...closed, code_given: true });
    now.account = account;
    delete instance.identity.operator;
    const { container } = await renderAt("/setup");
    await heading("Become the operator");
    expect(await axeViolations(container)).toEqual([]);
    await press("Make me the operator");
    await heading("Before you open");
    // The one the file amounts to already isn't offered twice.
    expect(await screen.findAllByRole("radio")).toHaveLength(3);
    expect(screen.getByRole("radio", { name: "What your instance file says" })).toBeChecked();
    expect(screen.getByText("who runs it")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await press("Open Hushfire");
    await heading("Hushfire is open");
    expect(sent.at(-1)).toEqual({
      path: "/api/setup/finish",
      body: { version: 1, loosen: false },
    });
    expect(await axeViolations(container)).toEqual([]);
  });

  it("asks before loosening what the instance file says", async () => {
    const { now, sent } = server({ ...closed, operator: true });
    now.account = account;
    const { container } = await renderAt("/setup");
    await heading("Before you open");
    await userEvent.click(await screen.findByRole("radio", { name: "Recommended" }));
    const looser = screen.getByRole("region", { name: "This is looser than your instance file" });
    expect(within(looser).getByText("Youngest age")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await press("Open Hushfire");
    expect(await screen.findByRole("alert")).toHaveTextContent(/Say that you want/);
    expect(sent).toEqual([]);
    // Choosing something else takes the agreement back.
    await userEvent.click(within(looser).getByRole("checkbox"));
    await userEvent.click(screen.getByRole("radio", { name: "Adults only" }));
    expect(screen.queryByRole("checkbox")).toBeNull();
    await userEvent.click(screen.getByRole("radio", { name: "Recommended" }));
    expect(screen.getByRole("checkbox")).not.toBeChecked();
    await userEvent.click(screen.getByRole("checkbox"));
    await press("Open Hushfire");
    await heading("Hushfire is open");
    expect(sent.at(-1)!.body).toEqual({ preset: "flagship", version: 1, loosen: true });
  });
});
