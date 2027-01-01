import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { instance } from "../instance";
import { renderAt } from "../test/render";
import type { Announcing, ConsoleRefused, Notices, PlanningRestart } from "./generated/protocol";

const { accounts } = structuredClone(instance);
let told: Notices;
let sent: unknown[];
let refusal: ConsoleRefused | undefined;

beforeEach(() => {
  instance.accounts = { ...accounts, methods: ["passkey"] };
  told = { announcement: null, restart: null };
  sent = [];
  refusal = undefined;
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    const no = (reason: string) =>
      Promise.resolve(Response.json({ reason, loosens: [] }, { status: 400 }));
    if (path === "/api/console/notices") {
      return refusal === "not-allowed" ? no(refusal) : Promise.resolve(Response.json(told));
    }
    if (init?.method !== "POST") return no("signed-out");
    const asked = JSON.parse(init.body as string) as Announcing & PlanningRestart;
    sent.push(asked);
    if (refusal) return no(refusal);
    if (path === "/api/console/announcement") {
      told.announcement = asked.words ? { id: "a", words: asked.words, ends: null } : null;
    } else told.restart = asked.minutes ? { id: "r", seconds: asked.minutes * 60 } : null;
    return Promise.resolve(new Response(null, { status: 204 }));
  });
});
afterEach(() => {
  instance.accounts = accounts;
  vi.unstubAllGlobals();
});

const part = (name: string) => screen.findByRole("region", { name });

describe("telling everyone", () => {
  it("posts an announcement, and removes it", async () => {
    const { container } = await renderAt("/console/notices");
    const region = await part("Announcement");
    expect(within(region).getByText("There isn't one.")).toBeVisible();
    await userEvent.click(within(region).getByRole("button", { name: "Post it" }));
    expect(within(region).getByRole("alert")).toHaveTextContent("Write something first.");
    expect(sent).toEqual([]);
    const words = within(region).getByLabelText("What to say");
    expect(words).toHaveAccessibleDescription(/Write something first/);
    await userEvent.type(words, "Games night is on Friday.");
    await userEvent.selectOptions(within(region).getByLabelText("How long to show it"), "A day");
    await userEvent.click(within(region).getByRole("button", { name: "Post it" }));
    expect(await within(region).findByText("Games night is on Friday.")).toBeVisible();
    expect(sent).toEqual([{ words: "Games night is on Friday.", hours: 24 }]);
    expect(words).toHaveValue("");
    expect(await axeViolations(container)).toEqual([]);

    await userEvent.click(within(region).getByRole("button", { name: "Remove it" }));
    expect(await within(region).findByText("There isn't one.")).toBeVisible();
    expect(sent[1]).toEqual({ words: null, hours: null });
    expect(within(region).getByRole("heading", { name: "Announcement" })).toHaveFocus();
  });

  it("warns of a restart in 10 minutes unless told otherwise, and calls it off", async () => {
    await renderAt("/console/notices");
    const region = await part("Planned restart");
    expect(within(region).getByText(/doesn't restart anything/)).toBeVisible();
    await userEvent.click(within(region).getByRole("button", { name: "Warn everyone" }));
    expect(await within(region).findByText(/^Everyone has been told/)).toBeVisible();
    expect(sent).toEqual([{ minutes: 10 }]);
    await userEvent.selectOptions(within(region).getByLabelText("When"), "In 30 minutes");
    await userEvent.click(within(region).getByRole("button", { name: "Change the time" }));
    expect(await within(region).findByRole("status")).toHaveTextContent("Changed.");
    await userEvent.click(within(region).getByRole("button", { name: "Call it off" }));
    expect(await within(region).findByText("None is planned.")).toBeVisible();
    expect(sent).toEqual([{ minutes: 10 }, { minutes: 30 }, { minutes: null }]);
    expect(within(region).getByRole("heading", { name: "Planned restart" })).toHaveFocus();
  });

  it("says why it wasn't posted, and keeps the words", async () => {
    refusal = "unavailable";
    await renderAt("/console/notices");
    const region = await part("Announcement");
    const words = within(region).getByLabelText("What to say");
    await userEvent.type(words, "Hello");
    await userEvent.click(within(region).getByRole("button", { name: "Post it" }));
    expect(await within(region).findByRole("alert")).toHaveTextContent("didn't answer");
    expect(words).toHaveValue("Hello");
  });

  it("is only for operators", async () => {
    refusal = "not-allowed";
    await renderAt("/console/notices");
    expect(await screen.findByRole("alert")).toHaveTextContent("Only an operator");
    expect(screen.queryByRole("textbox")).toBeNull();
  });
});
