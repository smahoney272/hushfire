import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { instance } from "../instance";
import { createI18n } from "../i18n";
import { renderAt } from "../test/render";
import type { Checklist, SafetyPage, SafetySettings } from "./generated/protocol";
import { meaning, settingNames, type SettingName } from "./words";

afterEach(() => vi.unstubAllGlobals());

const defaults: SafetySettings = {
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

/** What an operator who has filled in nothing about young people has said. */
const untold: Checklist = { lead: null, response_hours: null, waived: false };

const answers = (...pages: (SafetyPage | undefined)[]) =>
  vi.stubGlobal("fetch", (path: string) => {
    const page = path === "/api/safety" ? pages.shift() : undefined;
    return Promise.resolve(
      page
        ? Response.json(page)
        : new Response(null, { status: path === "/api/safety" ? 503 : 404 }),
    );
  });

const part = (name: string) =>
  within(screen.getByRole("heading", { level: 2, name }).closest("section")!);

describe("the Safety settings page", () => {
  it("is reached from every page, and says when nothing's different", async () => {
    answers({ settings: defaults, defaults, safeguarding: untold, countries: {}, departures: [] });
    const { container } = await renderAt("/");
    await userEvent.click(screen.getByRole("link", { name: "Safety settings" }));
    await screen.findByRole("heading", { level: 1, name: "Safety settings" });
    expect(await screen.findByText(/^Nothing\. This site uses/)).toBeVisible();
    expect(screen.queryByRole("heading", { level: 3 })).toBeNull();

    // Every setting is shown once.
    const rules = part("The rules now");
    expect(rules.getAllByRole("term")).toHaveLength(19);
    expect(rules.getByText("Everyone old enough to play here or adults only.")).toBeVisible();
    // This instance has the software's name. It's said once, as the instance's own.
    const said = screen.getByRole("main").textContent;
    expect(said.split(instance.identity.name)).toHaveLength(2);
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says what's different, which way, and what's recommended", async () => {
    answers({
      settings: { ...defaults, minimum_age: 16, direct_messages: "everyone" },
      defaults,
      safeguarding: untold,
      countries: {},
      departures: [
        { setting: "minimum_age", direction: "stricter" },
        { setting: "direct_messages", direction: "looser" },
      ],
    });
    const { container } = await renderAt("/safety");
    await screen.findByRole("heading", { level: 3, name: "Youngest age" });
    const cards = part("What's different here")
      .getAllByRole("heading", { level: 3 })
      .map((heading) => heading.closest("li")!);
    expect(cards).toHaveLength(2);
    expect(cards[0]).toHaveTextContent(/Stricter than recommended.*Here16\..*Recommended13\./);
    expect(cards[1]).toHaveTextContent(
      /Looser than recommended.*HereFrom anyone\..*RecommendedFrom friends, and people/,
    );
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says what's stricter for the people from some countries", async () => {
    answers({
      settings: defaults,
      defaults,
      safeguarding: untold,
      countries: { GB: { minimum_age: 16, direct_messages: "friends" } },
      departures: [],
    });
    const { container } = await renderAt("/safety");
    await screen.findByRole("heading", { level: 3, name: "United Kingdom" });
    const stricter = part("Stricter in some countries");
    expect(stricter.getAllByRole("term")).toHaveLength(2);
    expect(stricter.getByText(/^16\. Everyone/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("claims nothing about settings it can't read, and can try again", async () => {
    answers(undefined, {
      settings: defaults,
      defaults,
      safeguarding: untold,
      countries: {},
      departures: [],
    });
    const { container } = await renderAt("/safety");
    expect(await screen.findByRole("alert")).toHaveTextContent(/can't be shown/);
    expect(screen.queryByText("What's different here")).toBeNull();
    expect(screen.queryByText("The rules now")).toBeNull();
    // What needs no server is still there.
    expect(screen.getByText(/^Nobody under 13/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByText(/^Nothing\. This site uses/)).toBeVisible();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("names who runs it, and what they haven't said", async () => {
    answers({ settings: defaults, defaults, safeguarding: untold, countries: {}, departures: [] });
    const { identity, links } = structuredClone(instance);
    try {
      delete instance.identity.operator;
      instance.links = { source_code: links.source_code, privacy: "https://example.org/privacy" };
      const first = await renderAt("/safety");
      let who = part("Who runs this site");
      expect(who.getByRole("link", { name: "Privacy" })).toHaveAttribute(
        "href",
        "https://example.org/privacy",
      );
      const said = who.getAllByRole("listitem").map((item) => item.textContent);
      expect(said).toEqual([
        "Privacy",
        "who runs it",
        "its terms",
        "its rules for behaviour",
        "how to get help",
      ]);
      first.unmount();

      instance.identity.operator = "Lantern Games";
      const page = "https://example.org/x";
      instance.links = { ...instance.links, terms: page, community_rules: page, support: page };
      await renderAt("/safety");
      who = part("Who runs this site");
      expect(who.getByText(`${identity.name} is run by Lantern Games.`)).toBeVisible();
      expect(who.queryByText(/hasn't said/)).toBeNull();
    } finally {
      instance.identity = identity;
      instance.links = links;
    }
  });
});

describe("looking after young people", () => {
  const page = (safeguarding: Checklist): SafetyPage => ({
    settings: defaults,
    defaults,
    countries: {},
    departures: [],
    safeguarding,
  });
  const title = "Looking after young people";

  it("names who answers for it and how fast, once an operator has said", async () => {
    answers(page({ lead: "Sam Reed, safe@example.org", response_hours: 1, waived: false }));
    const { container } = await renderAt("/safety");
    await screen.findByRole("heading", { name: title });
    expect(part(title).getByText(/Sam Reed, safe@example\.org/)).toBeVisible();
    expect(part(title).getByText(/within 1 hour\./)).toBeVisible();
    expect(part(title).queryByText(/chose not to complete/)).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says when it was waived, and nothing when there's nothing to say", async () => {
    answers(page({ ...untold, waived: true }));
    const { unmount } = await renderAt("/safety");
    expect(await screen.findByText(/chose not to complete/)).toBeVisible();
    unmount();
    answers(page(untold));
    await renderAt("/safety");
    await screen.findByRole("heading", { name: "The rules now" });
    expect(screen.queryByRole("heading", { name: title })).toBeNull();
  });
});

describe("what a setting means", () => {
  const { t } = createI18n("Lantern Club", "en");
  const say = (name: SettingName, value: unknown) =>
    meaning(name, { ...defaults, [name]: value }, t, "en");

  it("has different words for each choice", () => {
    const permit = ["allowed", "off"];
    const choices: Record<SettingName, unknown[]> = {
      minimum_age: [13, 16, 18],
      audiences: [["mixed"], ["adults-only"], ["mixed", "adults-only"], ["teens-only"]],
      names: ["standard", "strict"],
      minors_and_adults: permit,
      minors_and_strangers: permit,
      protective_hold: ["on", "off"],
      minors_suggested: permit,
      minor_profiles: ["everyone", "members"],
      minor_histories: permit,
      minor_links: permit,
      minor_paid: permit,
      minors_broadcast: permit,
      direct_messages: ["everyone", "members", "friends", "off"],
      friend_requests: ["everyone", "members", "off"],
      private_voice: ["everyone", "not-across-ages", "off"],
      voice_wait: [0, 1, 24],
      video: ["everywhere", "adults-only-rooms", "off"],
      photos: ["everywhere", "adults-only-places", "off"],
      teens_only_staff: ["any-adult", "vetted", "vetted-team"],
    };
    expect([...settingNames].sort()).toEqual(Object.keys(defaults).sort());
    for (const [name, values] of Object.entries(choices)) {
      const words = values.map((value) => say(name as SettingName, value));
      expect(new Set(words).size, name).toBe(values.length);
      for (const said of words) expect(said, name).toMatch(/^[A-Z0-9].*\.$/);
      for (const said of words) expect(said, name).not.toContain("safety.");
    }
  });
});
