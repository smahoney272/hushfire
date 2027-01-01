import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { instance } from "../instance";
import { renderAt } from "../test/render";
import type { ChangingSafety, ConsoleRefusal, ConsoleSafety } from "./generated/protocol";

const settings: ConsoleSafety["settings"] = {
  minimum_age: 16,
  audiences: ["mixed", "adults-only"],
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
const adults: ConsoleSafety["settings"] = {
  ...settings,
  minimum_age: 18,
  audiences: ["adults-only"],
};

/** A server with these settings, that answers each change with the next refusal, if there is one. */
function server(team: string | null = "operator", ...refusals: Partial<ConsoleRefusal>[]) {
  const stored: ConsoleSafety = {
    version: 4,
    from_file: true,
    settings,
    presets: [
      { preset: "flagship", settings },
      { preset: "adults-only", settings: adults },
    ],
  };
  const sent: ChangingSafety[] = [];
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    const reply = (body: unknown, status = 200) => Promise.resolve(Response.json(body, { status }));
    if (path === "/api/account") {
      return reply({
        id: "a1",
        age_band: "18+",
        age_asked: null,
        country: null,
        methods: [],
        recovery_codes_left: 10,
        team,
        unseen: 0,
        profile: { name: null, pronouns: null, pronouns_for: "everyone", picture: null },
        photo: null,
        ban: null,
        hold: null,
      });
    }
    if (path !== "/api/console/safety") return reply({ reason: "signed-out" }, 401);
    if (team !== "operator") return reply({ reason: "not-allowed", loosens: [] }, 403);
    if (init?.method !== "POST") return reply(stored);
    const change = JSON.parse(init.body as string) as ChangingSafety;
    sent.push(change);
    const refusal = refusals.shift();
    if (refusal) return reply({ loosens: [], ...refusal }, 409);
    stored.settings = change.settings;
    stored.version += 1;
    stored.from_file = false;
    return Promise.resolve(new Response(null, { status: 204 }));
  });
  return { stored, sent };
}

const press = (name: string) => userEvent.click(screen.getByRole("button", { name }));
const heading = (name: string) => screen.findByRole("heading", { level: 1, name });
const setting = async (name: string) => within(await screen.findByRole("group", { name }));

const { accounts } = structuredClone(instance);
beforeEach(() => {
  instance.accounts = { ...accounts, methods: ["passkey"] };
});
afterEach(() => {
  instance.accounts = accounts;
  vi.unstubAllGlobals();
});

describe("changing safety settings", () => {
  it("shows what's in force, and saves a change", async () => {
    const { sent } = server();
    const { container } = await renderAt("/console/safety");
    const names = await setting("Names and pronouns");
    expect(names.getByRole("radio", { name: /Swearing is/ })).toBeChecked();
    expect(screen.getByText(/come from your instance file/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);

    await userEvent.click(names.getByRole("radio", { name: /swearing, sexual words/ }));
    expect(names.getByText("Changed, not saved yet")).toBeVisible();
    expect(screen.getByText("1 setting changed, not saved yet.")).toBeVisible();
    await press("Save");
    expect(await heading("Saved")).toHaveFocus();
    expect(sent).toEqual([
      { version: 4, settings: { ...settings, names: "strict" }, loosen: false },
    ]);

    await press("Change more");
    expect(await heading("Change safety settings")).toHaveFocus();
    expect(screen.getByText("You haven't changed anything.")).toBeVisible();
    expect(screen.queryByText(/come from your instance file/)).toBeNull();
  });

  it("says what loosening exposes, and changes nothing until it's agreed to", async () => {
    const loosens = { reason: "loosens", loosens: ["minors_and_adults"] } as const;
    const { sent } = server("operator", { ...loosens, loosens: [...loosens.loosens] });
    const { container } = await renderAt("/console/safety");
    const contact = await setting("Adults contacting under-18s");
    await userEvent.click(contact.getByRole("radio", { name: "Allowed outside games." }));
    await press("Save");
    expect(await heading("This loosens your safety settings")).toHaveFocus();
    expect(screen.getByText(/Adults can contact people under 18 privately/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);

    // Going back keeps the change, still unsaved.
    await press("Go back");
    const again = await setting("Adults contacting under-18s");
    expect(again.getByRole("radio", { name: "Allowed outside games." })).toBeChecked();
    expect(sent.map((change) => change.loosen)).toEqual([false]);
  });

  it("sends the agreement with the settings that were shown", async () => {
    const { sent } = server("operator", { reason: "loosens", loosens: ["minimum_age"] });
    await renderAt("/console/safety");
    await userEvent.click((await setting("Youngest age")).getByLabelText("13 or over"));
    await press("Save");
    await heading("This loosens your safety settings");
    await press("Loosen them");
    await heading("Saved");
    const change = { version: 4, settings: { ...settings, minimum_age: 13 } };
    expect(sent).toEqual([
      { ...change, loosen: false },
      { ...change, loosen: true },
    ]);
  });

  it("fills in a preset without saving it, and can undo it", async () => {
    const { sent } = server();
    await renderAt("/console/safety");
    const rooms = await setting("Who rooms can be for");
    await press("Adults only");
    expect(rooms.getByLabelText("Everyone old enough to play here")).not.toBeChecked();
    expect(screen.getByText("2 settings changed, not saved yet.")).toBeVisible();
    await press("Undo my changes");
    expect(rooms.getByLabelText("Everyone old enough to play here")).toBeChecked();
    expect(sent).toEqual([]);
  });

  it("shows the newest settings when someone else changed them first", async () => {
    const { stored } = server("operator", { reason: "stale" });
    await renderAt("/console/safety");
    const names = await setting("Names and pronouns");
    await userEvent.click(names.getByRole("radio", { name: /swearing, sexual words/ }));
    stored.settings = { ...settings, minimum_age: 13 };
    await press("Save");
    expect(await screen.findByRole("alert")).toHaveTextContent(/Someone else changed/);
    const age = await setting("Youngest age");
    await vi.waitFor(() => expect(age.getByLabelText("13 or over")).toBeChecked());
    expect(names.getByRole("radio", { name: /Swearing is/ })).toBeChecked();
  });

  it("asks for a number of hours", async () => {
    const { sent } = server();
    await renderAt("/console/safety");
    await screen.findByRole("group", { name: "Voice in public games" });
    const wait = screen.getByLabelText("Hours an account has to have existed");
    await userEvent.clear(wait);
    await press("Save");
    expect(screen.getByRole("alert")).toHaveTextContent("Give a number of hours");
    await userEvent.type(wait, "48");
    await press("Save");
    await heading("Saved");
    expect(sent.map((change) => change.settings.voice_wait)).toEqual([48]);
  });

  it("is only for operators", async () => {
    server("moderator");
    await renderAt("/console/safety");
    expect(await screen.findByRole("alert")).toHaveTextContent("Only an operator");
    expect(screen.queryByRole("link", { name: "Console" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Save" })).toBeNull();
  });

  it("is in the navigation for operators", async () => {
    server();
    await renderAt("/");
    expect(await screen.findByRole("link", { name: "Console" })).toBeVisible();
  });
});
