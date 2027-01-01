import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { instance } from "../instance";
import { renderAt } from "../test/render";
import type { Appointing, LogEntry, LogPage, TeamRow } from "./generated/protocol";

const op: TeamRow = { account: "id-op", role: "operator", address: "op@example.org" };
const mo: TeamRow = { account: "id-mo", role: "moderator", address: "mo@example.org" };
const passkey: TeamRow = { account: "id-pass", role: "auditor", address: null };

/** Answers each path, or refuses it. Someone in `team` is signed in. */
function server(role: string, answers: (path: string, sent?: unknown) => unknown) {
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    const sent = init?.body ? (JSON.parse(init.body as string) as unknown) : undefined;
    if (path === "/api/account") {
      const account = {
        id: "id-op",
        age_band: "18+",
        age_asked: null,
        country: null,
        methods: [],
        recovery_codes_left: 0,
        team: role,
        banned: false,
        unseen: 0,
        profile: { name: null, pronouns: null, pronouns_for: "everyone", picture: null },
        photo: null,
      };
      return Promise.resolve(Response.json(account));
    }
    const answer = answers(path, sent);
    if (typeof answer === "string") {
      return Promise.resolve(Response.json({ reason: answer, loosens: [] }, { status: 409 }));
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

describe("the team", () => {
  /** A team that changes as it's asked to. */
  function changing(refusal?: string) {
    let team = [op, mo, passkey];
    const sent: Appointing[] = [];
    server("operator", (path, body) => {
      if (path !== "/api/console/team") return "unavailable";
      if (!body) return team;
      const change = body as Appointing;
      sent.push(change);
      if (refusal) return refusal;
      team = team.filter((m) => m.account !== change.who);
      if (change.role) team.push({ account: "id-new", role: change.role, address: change.who });
      return null;
    });
    return sent;
  }

  it("lists everyone, and offers to remove all but operators", async () => {
    changing();
    const { container } = await renderAt("/console/team");
    const items = await screen.findAllByRole("listitem").then(() => {
      const list = screen.getByRole("region", { name: "Who's in it" });
      return within(list).getAllByRole("listitem");
    });
    expect(items).toHaveLength(3);
    expect(items[0]).toHaveTextContent("op@example.orgOperator. This is you");
    expect(within(items[0]!).queryByRole("button")).toBeNull();
    expect(items[2]).toHaveTextContent("No email address. Account id-passAuditor");
    expect(await axeViolations(container)).toEqual([]);
  });

  it("adds an auditor, and removes a moderator", async () => {
    const sent = changing();
    await renderAt("/console/team");
    const who = await screen.findByLabelText("Their email address or account id");
    await userEvent.type(who, " ada@example.org ");
    await userEvent.click(screen.getByRole("radio", { name: /^Auditor: reads/ }));
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("ada@example.org is an auditor now.")).toBeVisible();
    expect(who).toHaveValue("");

    await userEvent.click(screen.getByRole("button", { name: "Remove mo@example.org" }));
    expect(await screen.findByText(/^mo@example.org isn't in the team/)).toBeVisible();
    expect(screen.queryByRole("button", { name: "Remove mo@example.org" })).toBeNull();
    expect(screen.getByRole("heading", { name: "Who's in it" })).toHaveFocus();
    expect(sent).toEqual([
      { who: "ada@example.org", role: "auditor" },
      { who: "id-mo", role: null },
    ]);
  });

  it("says why someone wasn't added, and keeps what was typed", async () => {
    const sent = changing("no-account");
    await renderAt("/console/team");
    const who = await screen.findByLabelText("Their email address or account id");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Say who");
    expect(sent).toEqual([]);
    await userEvent.type(who, "nobody@example.org");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText(/^Nobody here has that/)).toBeVisible();
    expect(who).toHaveValue("nobody@example.org");
    expect(who).toHaveAccessibleDescription(/Nobody here has that/);
  });

  it("says a moderator has to be 18 or over, before and after asking", async () => {
    changing("under-18");
    await renderAt("/console/team");
    expect(await screen.findByRole("radio", { name: /^Moderator.*18 or over/ })).toBeChecked();
    await userEvent.type(
      screen.getByLabelText("Their email address or account id"),
      "teen@example.org",
    );
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText(/^Moderators have to be 18 or over/)).toBeVisible();
  });
});

describe("the audit log", () => {
  const person = { account: "id-op", address: "op@example.org", name: null, guest: null };
  const added: LogEntry = {
    number: 7,
    at: 1_790_000_000,
    says: {
      action: "team-changed",
      group: null,
      by: { ...person, role: "operator" },
      target: { account: "id-ben", address: null, name: null, guest: null, role: null },
      thing: null,
      before: null,
      after: { role: "moderator", other: null },
      reason: null,
      report: null,
    },
  };
  const pages: Record<string, LogPage> = {
    "/api/console/log": { entries: [added, { number: 6, at: 1, says: null }], earlier: 6 },
    "/api/console/log?before=6": {
      entries: [{ ...added, number: 5, says: { ...added.says!, by: null } }],
      earlier: null,
    },
  };

  it("is linked for an auditor, who's shown nothing else", async () => {
    server("auditor", (path) => pages[path] ?? "not-allowed");
    const { container } = await renderAt("/console/log");
    const nav = await screen.findByRole("link", { name: "Audit log" });
    expect(nav).toHaveAttribute("href", "/console/log");
    expect(screen.queryByRole("link", { name: "Moderation" })).toBeNull();
    expect(screen.queryByRole("link", { name: "Console" })).toBeNull();
    expect(await screen.findByRole("heading", { name: "Changed the team" })).toBeVisible();
    expect(screen.getByText("op@example.org (Operator)")).toBeVisible();
    expect(screen.getByText("id-ben")).toBeVisible();
    expect(screen.getByText("role: moderator")).toBeVisible();
    expect(screen.getByRole("heading", { name: "Kept from you" })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("carries on from the first of the earlier entries", async () => {
    server("operator", (path) => pages[path] ?? "not-allowed");
    await renderAt("/console/log");
    await userEvent.click(await screen.findByRole("button", { name: "Show earlier entries" }));
    expect(await screen.findByText("The server")).toBeVisible();
    expect(screen.getAllByRole("heading", { name: "Changed the team" })[1]).toHaveFocus();
    expect(screen.queryByRole("button", { name: "Show earlier entries" })).toBeNull();
  });

  it("says who it's for", async () => {
    server("moderator", () => "not-allowed");
    await renderAt("/console/log");
    expect(await screen.findByRole("alert")).toHaveTextContent("an operator or an auditor");
  });
});
