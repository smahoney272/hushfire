import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { instance } from "../instance";
import { renderAt } from "../test/render";

// Whether rooms are on is read once, as the app loads.
vi.mock("../instance", async (original) => {
  const { instance } = await original<typeof import("../instance")>();
  return { instance: { ...instance, rooms: { ...instance.rooms, online: "invite_only" } } };
});

const before = structuredClone(instance);
const source_code = instance.links.source_code;
const everything = {
  source_code,
  terms: "https://example.org/terms",
  privacy: "https://example.org/privacy",
  community_rules: "https://example.org/rules",
  support: "https://example.org/help",
};

beforeEach(() => {
  localStorage.clear();
  instance.accounts = { ...before.accounts, methods: ["passkey"] };
  // Enough of a browser with passkeys to be offered one.
  vi.stubGlobal("PublicKeyCredential", vi.fn());
  Object.defineProperty(navigator, "credentials", {
    configurable: true,
    value: { create: vi.fn() },
  });
  vi.stubGlobal("fetch", () =>
    Promise.resolve(Response.json({ reason: "signed-out" }, { status: 401 })),
  );
});
afterEach(() => {
  instance.accounts = before.accounts;
  instance.links = before.links;
  delete instance.identity.operator;
  Object.assign(instance.identity, before.identity);
  Reflect.deleteProperty(navigator, "credentials");
  vi.unstubAllGlobals();
});

/** Each place that asks for a month and year of birth, reached as people reach it. */
const places: [string, () => Promise<{ container: HTMLElement }>][] = [
  ["opening a room", () => renderAt("/online")],
  ["joining a room", () => renderAt("/online/0123456789abcdef0123456789abcdef")],
  [
    "making an account",
    async () => {
      const shown = await renderAt("/sign-in");
      await userEvent.click(
        await screen.findByRole("button", { name: "Make an account with a passkey" }),
      );
      return shown;
    },
  ],
];

describe.each(places)("before %s", (_, open) => {
  it("says what the site hasn't published, and doesn't stop anyone", async () => {
    delete instance.identity.operator;
    instance.links = { source_code, privacy: everything.privacy };
    const { container } = await open();
    await screen.findByLabelText("Month");
    const main = screen.getByRole("main");
    expect(main).toHaveTextContent(
      "This site hasn't told people who runs it, its terms, its rules for behaviour, or how to get help.",
    );
    expect(main.querySelector(`a[href="${everything.privacy}"]`)).toHaveTextContent("Privacy");
    expect(screen.getByRole("button", { name: "Continue" })).toBeEnabled();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("warns about nothing when it's all there, and links what to read", async () => {
    instance.identity.operator = "Ada";
    instance.links = everything;
    const { container } = await open();
    await screen.findByLabelText("Month");
    const main = screen.getByRole("main");
    expect(main).not.toHaveTextContent(/hasn't told people/);
    for (const link of [everything.terms, everything.privacy, everything.community_rules]) {
      expect(main.querySelector(`a[href="${link}"]`)).toBeVisible();
    }
    expect(await axeViolations(container)).toEqual([]);
  });
});
