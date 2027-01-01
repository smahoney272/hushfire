import { axeViolations } from "@hushfire/ui/testing";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type {
  ConsoleRefused,
  LogEntry,
  LogPerson,
  OwnerlessSpace,
  PlaceLog,
} from "../console/generated/protocol";
import { instance } from "../instance";
import { renderAt } from "../test/render";

class No {
  constructor(readonly reason: ConsoleRefused) {}
}

let sent: [string, unknown][];
/** A server that answers with what `reply` makes of a request, and nothing for `null`. */
function server(reply: (path: string, body: unknown) => unknown) {
  sent = [];
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    const body: unknown = init?.body ? JSON.parse(init.body as string) : undefined;
    if (path === "/api/account") {
      const signedOut = { reason: "signed-out", tries_left: null };
      return Promise.resolve(Response.json(signedOut, { status: 401 }));
    }
    if (body !== undefined) sent.push([path, body]);
    const answer = reply(path, body);
    if (answer instanceof No) {
      const refusal = { reason: answer.reason, loosens: [] };
      return Promise.resolve(Response.json(refusal, { status: 403 }));
    }
    if (answer === null) return Promise.resolve(new Response(null, { status: 204 }));
    return Promise.resolve(Response.json(answer));
  });
}

const { accounts } = structuredClone(instance);
beforeEach(() => {
  instance.accounts = { ...accounts, methods: ["passkey"] };
});
afterEach(() => {
  instance.accounts = accounts;
  vi.unstubAllGlobals();
});

const person = (name: string | null, role: LogPerson["role"] = null): LogPerson => ({
  account: null,
  address: null,
  name,
  guest: null,
  role,
});
const nothing = {
  group: null,
  target: null,
  thing: null,
  before: null,
  after: null,
  reason: null,
  report: null,
};
const log = (entries: LogEntry[], earlier: number | null = null): PlaceLog => ({
  name: "Night Owls",
  group: false,
  page: { entries, earlier },
});

describe("a space's log", () => {
  const ban: LogEntry = {
    number: 9,
    at: 1_700_000_000,
    says: {
      ...nothing,
      action: "action-taken",
      by: person("Mo", "moderator"),
      target: person("Cai"),
      group: "Card nights",
      after: { ends: 1_700_600_000, kind: "ban", action: "a-secret-id" },
      report: "a-case-id",
      reason: "Shouting.",
    },
  };
  const owner: LogEntry = {
    number: 8,
    at: 1_700_000_000,
    says: {
      ...nothing,
      action: "role-changed",
      by: person(null, "operator"),
      target: person("Ana"),
      before: { roles: [] },
      after: { roles: ["owner", "moderator"] },
    },
  };

  it("says in everyday words what was done, and shows more when asked", async () => {
    server((path) =>
      path.endsWith("?before=8") ? log([{ number: 3, at: 1, says: null }]) : log([ban, owner], 8),
    );
    const { container } = await renderAt("/spaces/s1/log");
    expect(await screen.findByText(/have done in Night Owls/)).toBeVisible();
    const [first, second] = screen
      .getAllByRole("listitem")
      .filter((li) => within(li).queryByRole("heading"));
    expect(first).toHaveTextContent(/Mo \(Moderator\)/);
    expect(first).toHaveTextContent(/AfterBan\. It ends on [^.]*Why/);
    expect(first).toHaveTextContent("GroupCard nights");
    expect(first).not.toHaveTextContent(/a-secret-id|a-case-id/);
    expect(second).toHaveTextContent("Someone who isn't in it (Operator)");
    expect(second).toHaveTextContent("BeforeNo role");
    expect(second).toHaveTextContent("AfterOwner, Moderator");
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Show earlier entries" }));
    expect(await screen.findByRole("heading", { name: "Kept from you" })).toHaveFocus();
    expect(screen.getByText(/This is about you/)).toBeVisible();
    expect(screen.getByRole("link", { name: "Go to Night Owls" })).toHaveAttribute(
      "href",
      "/spaces/s1",
    );
  });

  it("says who can read it to someone who can't", async () => {
    server(() => new No("not-allowed"));
    await renderAt("/groups/g1/log");
    expect(await screen.findByText("Only people whose role lets them can see this.")).toBeVisible();
  });
});

describe("spaces with no owner", () => {
  const owls: OwnerlessSpace = {
    id: "s1",
    name: "Night Owls",
    members: 3,
    owner_banned: false,
    owner_not_vetted: false,
    candidates: [
      { member: "m-mo", name: "Mo", role: "moderator" },
      { member: "m-bo", name: "Bo", role: null },
    ],
  };

  it("are given one of their members", async () => {
    let now = [owls];
    server((path) => {
      if (!path.endsWith("/owner")) return path === "/api/console/spaces" ? now : [];
      now = [];
      return null;
    });
    const { container } = await renderAt("/console/spaces");
    expect(await screen.findByText(/Its owner has deleted their account/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    const who = screen.getByLabelText("Who should own it?");
    expect(who).toHaveDisplayValue("Mo (Moderator)");
    await userEvent.selectOptions(who, "Bo");
    await userEvent.click(screen.getByRole("button", { name: /Make them the owner/ }));
    expect(await screen.findByText("Bo owns Night Owls now.")).toBeVisible();
    expect(sent).toEqual([["/api/console/spaces/s1/owner", { member: "m-bo" }]]);
    expect(screen.getByRole("heading", { level: 1 })).toHaveFocus();
    expect(screen.getByText("Every one has an owner.")).toBeVisible();
  });

  it("says why someone can't own it, and shows who still could", async () => {
    let now = [owls];
    server((path) => {
      if (!path.endsWith("/owner")) return path === "/api/console/spaces" ? now : [];
      now = [{ ...owls, candidates: owls.candidates.slice(1) }];
      return new No("cant-own");
    });
    await renderAt("/console/spaces");
    await userEvent.click(await screen.findByRole("button", { name: /Make them the owner/ }));
    expect(await screen.findByRole("alert")).toHaveTextContent("They can't own it now");
    await waitFor(() => expect(screen.getByLabelText("Who should own it?")).toHaveValue("m-bo"));
  });

  it("can be deleted when nobody in it could be", async () => {
    let now = [{ ...owls, owner_banned: true, candidates: [] }];
    server((path) => {
      if (!path.endsWith("/delete")) return path === "/api/console/spaces" ? now : [];
      now = [];
      return null;
    });
    const { container } = await renderAt("/console/spaces");
    expect(await screen.findByText(/Its owner is banned/)).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Delete Night Owls" }));
    expect(sent).toEqual([]);
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Yes, delete Night Owls for good" }));
    expect(await screen.findByText("Night Owls is gone.")).toBeVisible();
    expect(sent).toEqual([["/api/spaces/s1/delete", {}]]);
  });
});
