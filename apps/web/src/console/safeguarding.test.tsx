import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { renderAt } from "../test/render";
import type { ConsoleSafeguarding, FillingIn, VettedRow, Vetting } from "./generated/protocol";

const mo: VettedRow = {
  account: "id-mo",
  address: "mo@example.org",
  checked_on: "2026-01-31",
  in_team: true,
};
const nothing: ConsoleSafeguarding = {
  checklist: { lead: null, response_hours: null, waived: false },
  ready: false,
  offered: false,
  vetted: [],
};

afterEach(() => vi.unstubAllGlobals());

/** A server that keeps what it's sent, and refuses to waive the checklist without agreement. */
function server(start: ConsoleSafeguarding, refusal?: string) {
  let now = start;
  const sent: (FillingIn | Vetting)[] = [];
  const refuse = (reason: string) =>
    Promise.resolve(Response.json({ reason, loosens: [] }, { status: 409 }));
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    const body = init?.body ? (JSON.parse(init.body as string) as unknown) : undefined;
    if (path === "/api/console/safeguarding" && !body) return Promise.resolve(Response.json(now));
    if (path !== "/api/console/safeguarding" && path !== "/api/console/vetted") {
      return Promise.resolve(new Response(null, { status: 404 }));
    }
    sent.push(body as FillingIn | Vetting);
    if (refusal) return refuse(refusal);
    if (path === "/api/console/vetted") {
      const { who, checked_on } = body as Vetting;
      const others = now.vetted.filter(({ account }) => account !== who);
      const row = { account: "id-new", address: who, in_team: false };
      now = { ...now, vetted: checked_on ? [...others, { ...row, checked_on }] : others };
    } else {
      const { agreed, ...checklist } = body as FillingIn;
      if (checklist.waived && !agreed) return refuse("loosens");
      now = { ...now, checklist, ready: true };
    }
    return Promise.resolve(new Response(null, { status: 204 }));
  });
  return sent;
}

const open = () => renderAt("/console/safeguarding");

describe("the safeguarding checklist", () => {
  it("is saved, and says when it's enough", async () => {
    const sent = server(nothing);
    const { container } = await open();
    expect(await screen.findByText("You can't offer them yet.")).toBeVisible();
    await userEvent.type(screen.getByLabelText(/^Who answers/), "Sam Reed");
    await userEvent.type(screen.getByLabelText(/^Hours to look/), "1x2");
    await userEvent.click(screen.getByRole("button", { name: "Save the checklist" }));
    expect(await screen.findByText("Saved.")).toBeVisible();
    expect(sent).toEqual([{ lead: "Sam Reed", response_hours: 12, waived: false, agreed: false }]);
    expect(screen.getByText(/^Everything's in place/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("is only waived by someone who's been told what that means", async () => {
    const sent = server(nothing);
    const { container } = await open();
    const waive = await screen.findByRole("checkbox", { name: /^Waive the checklist/ });
    await userEvent.click(waive);
    await userEvent.click(screen.getByRole("button", { name: "Save the checklist" }));
    const sure = await screen.findByRole("heading", { name: "Go without the checklist?" });
    expect(sure).toHaveFocus();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Go back" }));
    expect(waive).not.toBeChecked();
    expect(screen.getByRole("heading", { name: "The checklist" })).toHaveFocus();

    await userEvent.click(waive);
    await userEvent.click(screen.getByRole("button", { name: "Save the checklist" }));
    await userEvent.click(await screen.findByRole("button", { name: "Waive it" }));
    expect(await screen.findByText("Saved.")).toBeVisible();
    expect(sent.map((list) => "agreed" in list && list.agreed)).toEqual([false, false, true]);
  });

  it("says when it's come undone while they're offered", async () => {
    server({ ...nothing, offered: true });
    await open();
    expect(await screen.findByText(/the checklist isn't complete any more/)).toBeVisible();
  });

  it("says why it can't change", async () => {
    server({ ...nothing, offered: true, ready: true }, "checklist-in-use");
    await open();
    expect(await screen.findByText("You offer them now.")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Save the checklist" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(/are on, and need this/);
  });
});

describe("who's been vetted", () => {
  const list = () => screen.getByRole("region", { name: "Who's been vetted" });

  it("lists them, and takes someone off it", async () => {
    const sent = server({ ...nothing, vetted: [mo] });
    await open();
    const item = await within(await screen.findByRole("region", { name: /vetted/ })).findByRole(
      "listitem",
    );
    expect(item).toHaveTextContent("mo@example.orgChecked on January 31, 2026. In your team.");
    await userEvent.click(within(item).getByRole("button"));
    expect(await screen.findByText("mo@example.org no longer counts as vetted.")).toBeVisible();
    expect(sent).toEqual([{ who: "id-mo", checked_on: null }]);
    expect(within(list()).queryByRole("listitem")).toBeNull();
    expect(screen.getByRole("heading", { name: "Who's been vetted" })).toHaveFocus();
  });

  it("records a check, and needs to know who and when", async () => {
    const sent = server(nothing);
    await open();
    await userEvent.type(await screen.findByLabelText(/^Their email address/), "vera@example.org");
    await userEvent.click(screen.getByRole("button", { name: "Record it" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Say who, and when");
    expect(sent).toEqual([]);
    await userEvent.type(screen.getByLabelText(/^When the check/), "2026-03-01");
    await userEvent.click(screen.getByRole("button", { name: "Record it" }));
    expect(await screen.findByText("vera@example.org counts as vetted now.")).toBeVisible();
    expect(sent).toEqual([{ who: "vera@example.org", checked_on: "2026-03-01" }]);
  });

  it("says when someone's too young", async () => {
    server(nothing, "under-18");
    await open();
    await userEvent.type(await screen.findByLabelText(/^Their email address/), "tia@example.org");
    await userEvent.type(screen.getByLabelText(/^When the check/), "2026-03-01");
    await userEvent.click(screen.getByRole("button", { name: "Record it" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Only someone 18 or over");
  });
});
