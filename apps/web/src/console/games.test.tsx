import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { instance } from "../instance";
import { renderAt } from "../test/render";
import type { ConsoleRefused, GameOffer } from "./generated/protocol";

/** A server with these games, that refuses to list or change them with a reason, if it has one. */
function server(games: GameOffer[], refuse: { look?: ConsoleRefused; change?: ConsoleRefused }) {
  const sent: GameOffer[][] = [];
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    const no = (reason: string) =>
      Promise.resolve(Response.json({ reason, loosens: [] }, { status: 400 }));
    if (path !== "/api/console/games") return no("signed-out");
    if (init?.method !== "POST") {
      return refuse.look ? no(refuse.look) : Promise.resolve(Response.json(games));
    }
    const changes = JSON.parse(init.body as string) as GameOffer[];
    sent.push(changes);
    if (refuse.change) return no(refuse.change);
    for (const { game, offered } of changes) {
      games = games.map((g) => (g.game === game ? { game, offered } : g));
    }
    return Promise.resolve(new Response(null, { status: 204 }));
  });
  return sent;
}

const both = [
  { game: "werewolf", offered: true },
  { game: "low-tide", offered: false },
];
const save = () => userEvent.click(screen.getByRole("button", { name: "Save" }));
const box = (name: string) => screen.findByRole("checkbox", { name });

const { accounts } = structuredClone(instance);
beforeEach(() => {
  instance.accounts = { ...accounts, methods: ["passkey"] };
});
afterEach(() => {
  instance.accounts = accounts;
  vi.unstubAllGlobals();
});

describe("choosing the games offered", () => {
  it("shows which are on, and sends only what changed", async () => {
    const sent = server(both, {});
    const { container } = await renderAt("/console/games");
    expect(await box("Folk Werewolf")).toBeChecked();
    expect(await box("Low Tide")).not.toBeChecked();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(await box("Low Tide"));
    await save();
    expect(await screen.findByText(/^Saved\./)).toBeVisible();
    expect(sent).toEqual([[{ game: "low-tide", offered: true }]]);
    expect(await box("Low Tide")).toBeChecked();
    // What was saved is what the next change is compared with.
    await save();
    expect(screen.getByRole("alert")).toHaveTextContent("You haven't changed anything.");
    expect(sent).toHaveLength(1);
  });

  it("keeps at least one on", async () => {
    const sent = server(both, {});
    await renderAt("/console/games");
    await userEvent.click(await box("Folk Werewolf"));
    await save();
    expect(screen.getByRole("alert")).toHaveTextContent("Leave at least one game on.");
    expect(sent).toEqual([]);
  });

  it("says why the server wouldn't, and keeps the choice", async () => {
    server(both, { change: "unavailable" });
    await renderAt("/console/games");
    await userEvent.click(await box("Low Tide"));
    await save();
    expect(await screen.findByRole("alert")).toHaveTextContent("didn't answer");
    expect(await box("Low Tide")).toBeChecked();
    expect(screen.queryByText(/^Saved\./)).toBeNull();
  });

  it("is only for operators", async () => {
    server(both, { look: "not-allowed" });
    await renderAt("/console/games");
    expect(await screen.findByRole("alert")).toHaveTextContent("Only an operator");
    expect(screen.queryByRole("checkbox")).toBeNull();
  });
});
