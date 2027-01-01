import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { instance } from "../instance";
import { renderAt } from "../test/render";
import type { ConsoleRefused, Dashboard, UpdateCheck } from "./generated/protocol";

const nothing = { waiting: 0, late: 0, oldest: null };
const quiet: Dashboard = {
  version: "1.2.3",
  valkey: true,
  mail: null,
  usage: { people: 0, games: 0 },
  urgent: nothing,
  reports: nothing,
  claimed: 0,
  appeals: nothing,
  ownerless: 0,
  packs: 0,
};

/** A server whose dashboard, or refusal, a test changes as it goes. */
function server(first: Dashboard | ConsoleRefused, update: UpdateCheck = { state: "off" }) {
  const now = { answer: first };
  vi.stubGlobal("fetch", (path: string) =>
    Promise.resolve(
      path === "/api/console/update"
        ? Response.json(update)
        : path === "/api/console" && typeof now.answer === "object"
          ? Response.json(now.answer)
          : Response.json({ reason: now.answer, loosens: [] }, { status: 403 }),
    ),
  );
  return now;
}

/** What's shown beside a name. */
const shown = async (name: string) => {
  const term = await screen.findByText(name, { selector: "dt" });
  return term.nextElementSibling;
};

const { accounts, links, identity } = structuredClone(instance);
beforeEach(() => {
  instance.accounts = { ...accounts, methods: ["passkey"] };
});
afterEach(() => {
  instance.accounts = accounts;
  instance.links = links;
  Object.assign(instance.identity, identity);
  vi.unstubAllGlobals();
});

describe("the dashboard", () => {
  it("shows what's waiting, how old it is and what's late", async () => {
    server({
      ...quiet,
      urgent: { waiting: 3, late: 2, oldest: 1_766_000_000 },
      claimed: 4,
      ownerless: 1,
      usage: { people: 12, games: 2 },
    });
    const { container } = await renderAt("/console");
    const urgent = await shown("Urgent reports");
    expect(urgent).toHaveTextContent(/^3The oldest came in .*2025.*2 are late\.$/);
    expect(await shown("Other reports")).toHaveTextContent(/^0$/);
    expect(await shown("Being looked at")).toHaveTextContent(/^4$/);
    expect(await shown("People in rooms")).toHaveTextContent(/^12$/);
    expect(await shown("Games being played")).toHaveTextContent(/^2$/);
    expect(await shown("Version")).toHaveTextContent("1.2.3");
    const main = within(screen.getByRole("main"));
    expect(main.getByRole("link", { name: "Go to moderation" })).toHaveAttribute(
      "href",
      "/moderation",
    );
    expect(await shown("Spaces with no owner")).toHaveTextContent(/^1$/);
    expect(main.getByRole("link", { name: "Give them owners" })).toHaveAttribute(
      "href",
      "/console/spaces",
    );
    expect(main.getByRole("link", { name: "Safety settings" })).toHaveAttribute(
      "href",
      "/console/safety",
    );
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says when Valkey isn't answering, and checks again when asked", async () => {
    const now = server({ ...quiet, valkey: false });
    const { container } = await renderAt("/console");
    expect(await shown("Shared store (Valkey)")).toHaveTextContent("Not answering");
    expect(screen.getByText(/nobody can sign in/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    now.answer = quiet;
    await userEvent.click(screen.getByRole("button", { name: "Check again" }));
    await vi.waitFor(() => expect(screen.queryByText("Not answering")).toBeNull());
  });

  it("says whether the mail server answers, if there is one", async () => {
    const now = server(quiet);
    const { container } = await renderAt("/console");
    await shown("Shared store (Valkey)");
    expect(screen.queryByText("Mail server")).toBeNull();
    now.answer = { ...quiet, mail: false };
    await userEvent.click(screen.getByRole("button", { name: "Check again" }));
    expect(await shown("Mail server")).toHaveTextContent("Not answering");
    expect(screen.getByText(/nobody gets sign-in codes/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    now.answer = { ...quiet, mail: true };
    await userEvent.click(screen.getByRole("button", { name: "Check again" }));
    await vi.waitFor(() => expect(screen.queryByText("Not answering")).toBeNull());
    expect(await shown("Mail server")).toHaveTextContent("Answering");
  });

  it("stops showing old numbers when the server stops answering", async () => {
    const now = server(quiet);
    await renderAt("/console");
    await shown("Version");
    now.answer = "unavailable";
    await userEvent.click(screen.getByRole("button", { name: "Check again" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("didn't answer");
    expect(screen.queryByText("Version")).toBeNull();
    now.answer = quiet;
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    await shown("Version");
  });

  it("lists what the instance hasn't told people, until it has", async () => {
    server(quiet);
    instance.links = { source_code: links.source_code, terms: "https://example.org/terms" };
    delete instance.identity.operator;
    const { unmount } = await renderAt("/console");
    await shown("Version");
    expect(screen.getByText("who runs it")).toBeVisible();
    expect(screen.queryByText("its terms")).toBeNull();
    unmount();

    const page = "https://example.org/page";
    instance.identity.operator = "Ada";
    instance.links = { ...instance.links, privacy: page, community_rules: page, support: page };
    await renderAt("/console");
    await shown("Version");
    expect(screen.queryByText(/hasn't said these/)).toBeNull();
  });

  it("is only for operators", async () => {
    server("not-allowed");
    await renderAt("/console");
    expect(await screen.findByRole("alert")).toHaveTextContent("Only an operator");
    expect(screen.queryByText("Version")).toBeNull();
  });
});

describe("the update check", () => {
  it("says there's a newer version, and where to read about it", async () => {
    const notes = "https://example.org/releases/1.3.0";
    server(quiet, { state: "newer", version: "1.3.0", security: false, notes });
    const { container } = await renderAt("/console");
    expect(await screen.findByText(/Version 1\.3\.0 is out\./)).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "What's new in it" })).toHaveAttribute("href", notes);
    expect(screen.queryByText(/security problem/)).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says so when a security problem has been fixed", async () => {
    server(quiet, { state: "newer", version: "1.3.0", security: true, notes: null });
    await renderAt("/console");
    expect(await screen.findByText(/security problem has been fixed/)).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "What's new in it" })).toBeNull();
  });

  it.each([
    ["current", "This is the latest version."],
    ["unknown", "Couldn't find out whether there's a newer version."],
  ] as const)("says when it's %s", async (state, words) => {
    server(quiet, { state });
    await renderAt("/console");
    expect(await screen.findByText(words)).toBeInTheDocument();
  });

  it("says nothing when it's off", async () => {
    server(quiet);
    await renderAt("/console");
    expect(await screen.findByText("1.2.3")).toBeInTheDocument();
    expect(screen.queryByText(/version is|newer version|latest version/)).toBeNull();
  });
});
