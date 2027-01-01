import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { loadEngine } from "@hushfire/engine/board";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { renderInApp } from "../../test/render";
import { InPersonScreen } from "../InPersonScreen";
import { keysOf, newCode, seal } from "./backup";

// This instance has rooms on, so phones can join an in-person game.
vi.mock("../../instance", async (original) => {
  const { instance } = await original<typeof import("../../instance")>();
  return { instance: { ...instance, rooms: { ...instance.rooms, online: "invite_only" } } };
});

const bytes = readFileSync(
  resolve(import.meta.dirname, "../../../../../packages/engine/pkg/board_bg.wasm"),
);
const load = () => loadEngine(bytes);
const players = ["Ana", "Ben", "Cai", "Dee", "Eli"];
const room = "0123456789abcdef0123456789abcdef";

/** Stands in for the browser's WebSocket. Nothing answers. */
class QuietSocket {
  static readonly OPEN = 1;
  readyState = 0;
  onopen = null;
  onmessage = null;
  onclose = null;
  send() {}
  close() {}
}

type Fetched = (path: string, init?: RequestInit) => Promise<Response>;
const answering = (answer: Fetched) => {
  const fetched = vi.fn<Fetched>(answer);
  vi.stubGlobal("fetch", fetched);
  return fetched;
};

async function noViolations() {
  const results = await axe.run(document.body, { rules: { "color-contrast": { enabled: false } } });
  expect(results.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join()}`)).toEqual(
    [],
  );
}

beforeEach(() => {
  localStorage.clear();
  vi.stubGlobal("WebSocket", QuietSocket);
});
afterEach(() => vi.unstubAllGlobals());

describe("players' phones for an in-person game", () => {
  it("opens a room after the age screen, and shows its link and backup code", async () => {
    const fetched = answering(() =>
      Promise.resolve(Response.json({ room, key: "narrator-key", you: 0 })),
    );
    renderInApp(<InPersonScreen load={load} />);
    await userEvent.type(await screen.findByLabelText("Who's playing?"), players.join("\n"));
    await userEvent.click(screen.getByRole("button", { name: "Start the game" }));
    const phones = screen.getByRole("region", { name: "Players' phones" });
    await noViolations();
    await userEvent.click(within(phones).getByRole("checkbox", { name: "Nominating and voting" }));
    await userEvent.click(within(phones).getByRole("checkbox", { name: /claim/ }));

    await userEvent.click(
      within(phones).getByRole("button", { name: "Let players use their phones" }),
    );
    await userEvent.selectOptions(screen.getByLabelText("Month"), "4");
    await userEvent.type(screen.getByLabelText("Year"), "1990");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));

    expect(await screen.findByLabelText("Invite link")).toHaveValue(
      `${window.location.origin}/online/${room}`,
    );
    const opening = fetched.mock.calls.find(([path]) => path === "/api/rooms");
    const sent = JSON.parse(opening?.[1]?.body as string) as {
      game: string;
      relay: { proof: string };
      without: string[];
    };
    expect(sent.without).toEqual(["claims"]);
    expect(sent.game).toBe("werewolf");
    expect(sent.relay.proof).toMatch(/^[0-9a-f]{64}$/);
    // The code never leaves the device: only the proof made from it does.
    const code = within(phones).getByText(/^[0-9A-Z]{4}(-[0-9A-Z]{1,4})+$/).textContent;
    for (const [, init] of fetched.mock.calls)
      expect((init?.body as string | undefined) ?? "").not.toContain(code);
    expect(within(phones).getByText(/Nobody else can read the backup/)).toBeVisible();
    // What phones are for was chosen before they joined, and can still change.
    expect(
      within(phones).getByRole("checkbox", { name: "Nominating and voting" }),
    ).not.toBeChecked();
    expect(within(phones).getByRole("checkbox", { name: "Seeing their role" })).toBeChecked();
    await noViolations();
  });

  it("carries on a game from its backup with the link and the code", async () => {
    const engine = await load();
    const board = engine.start("werewolf", players.length, Math.floor(Date.now() / 1000));
    const code = newCode();
    const keys = await keysOf(code);
    if (!keys) throw new Error("no keys");
    const sealed = await seal(keys.key, JSON.stringify({ board: board.save(), names: players }));
    const fetched = answering((path) =>
      Promise.resolve(
        path.endsWith("/restore")
          ? Response.json({ key: "new-key" })
          : new Response(sealed, { status: 200 }),
      ),
    );
    renderInApp(<InPersonScreen load={load} />);
    const form = await screen.findByRole("form", { name: "Carry on a game from another device" });
    await noViolations();
    await userEvent.type(
      within(form).getByLabelText("The game's link"),
      `https://x.test/online/${room}`,
    );
    await userEvent.type(within(form).getByLabelText("Backup code"), code.toLowerCase());
    await userEvent.click(within(form).getByRole("button", { name: "Carry on the game" }));

    expect(await screen.findByRole("region", { name: "Players' phones" })).toHaveTextContent(code);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Setting up");
    const restoring = fetched.mock.calls.find(([path]) => path.endsWith("/restore"));
    expect(JSON.parse(restoring?.[1]?.body as string)).toEqual({ proof: keys.proof });
  });

  it("says when the link and the code don't go together", async () => {
    answering(() => Promise.resolve(Response.json({ reason: "wrong-code" }, { status: 404 })));
    renderInApp(<InPersonScreen load={load} />);
    const form = await screen.findByRole("form", { name: "Carry on a game from another device" });
    await userEvent.type(within(form).getByLabelText("The game's link"), room);
    await userEvent.type(within(form).getByLabelText("Backup code"), newCode());
    await userEvent.click(within(form).getByRole("button", { name: "Carry on the game" }));
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("don't go together"));
    await noViolations();
  });
});
