import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { renderAt } from "../test/render";
import type { ChangingCountry, ConsoleCountries } from "./generated/protocol";
import { stricterIn } from "./options";

const settings: ConsoleCountries["settings"] = {
  minimum_age: 13,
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

/** A server with these countries, which asks before it loosens anything. */
function server(countries: ConsoleCountries["countries"], looks_up = true) {
  const stored: ConsoleCountries = { version: 2, looks_up, settings, countries };
  const sent: ChangingCountry[] = [];
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    const reply = (body: unknown, status = 200) => Promise.resolve(Response.json(body, { status }));
    if (path !== "/api/console/countries") return reply({ reason: "signed-out" }, 401);
    if (init?.method !== "POST") return reply(stored);
    const change = JSON.parse(init.body as string) as ChangingCountry;
    sent.push(change);
    const had = Object.keys(stored.countries[change.country] ?? {});
    const loosens = had.filter((name) => !(name in change.settings));
    if (loosens.length > 0 && !change.loosen) return reply({ reason: "loosens", loosens }, 409);
    stored.countries = { ...stored.countries, [change.country]: change.settings };
    if (Object.keys(change.settings).length === 0) stored.countries = {};
    stored.version += 1;
    return Promise.resolve(new Response(null, { status: 204 }));
  });
  return sent;
}

const press = (name: string) => userEvent.click(screen.getByRole("button", { name }));
const heading = (name: string) => screen.findByRole("heading", { level: 1, name });

afterEach(() => {
  vi.unstubAllGlobals();
});

it("makes a country stricter, and offers nothing looser than everyone has", async () => {
  const sent = server({}, false);
  const { container } = await renderAt("/console/countries");
  expect(await screen.findByText("No country has stricter settings.")).toBeVisible();
  expect(screen.getByText(/can't tell where a connection is from/)).toBeVisible();
  expect(await axeViolations(container)).toEqual([]);
  await userEvent.selectOptions(screen.getByLabelText("Another country"), "United Kingdom");
  await press("Choose its settings");
  expect(await heading("United Kingdom")).toHaveFocus();
  expect(await axeViolations(container)).toEqual([]);

  const messages = within(screen.getByRole("group", { name: "Direct messages" }));
  const choices = messages.getAllByRole("radio");
  expect(choices).toHaveLength(3);
  expect(choices[0]).toBeChecked();
  // What a place decides isn't a country's.
  expect(screen.queryByRole("group", { name: "Names and pronouns" })).toBeNull();
  await press("Save this country");
  expect(screen.getByRole("alert")).toHaveTextContent(/haven't changed/);
  await userEvent.click(choices[1]!);
  await press("Save this country");
  expect(await screen.findByRole("heading", { level: 2, name: "United Kingdom" })).toBeVisible();
  expect(sent).toEqual([
    { version: 2, country: "GB", settings: { direct_messages: "friends" }, loosen: false },
  ]);
});

it("asks before a country goes back to what everyone has", async () => {
  const sent = server({ GB: { minimum_age: 16 } });
  await renderAt("/console/countries");
  await screen.findByText(/New accounts get the country/);
  await press("Change United Kingdom");
  await heading("United Kingdom");
  await press("Same as everyone");
  await press("Save this country");
  expect(await heading("This loosens your safety settings")).toHaveFocus();
  await press("Go back");
  await press("Save this country");
  await heading("This loosens your safety settings");
  await press("Loosen them");
  expect(await screen.findByText("No country has stricter settings.")).toBeVisible();
  expect(sent.map(({ loosen, settings: its }) => [loosen, its])).toEqual([
    [false, {}],
    [false, {}],
    [true, {}],
  ]);
});

it("keeps only what's stricter", () => {
  expect(stricterIn(settings, { ...settings, voice_wait: 3 })).toEqual({});
  expect(stricterIn(settings, { ...settings, voice_wait: 72, video: "off" })).toEqual({
    voice_wait: 72,
    video: "off",
  });
});
