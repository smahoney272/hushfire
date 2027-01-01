import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { loadEngine } from "@hushfire/engine/board";
import { act, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { renderInApp } from "../../test/render";
import { FakeSocket, latest } from "../../test/socket";
import { InPersonScreen } from "../InPersonScreen";
import { keysOf, newCode, seal } from "../phones/backup";
import { arrivingIn, movingLink } from "./link";

// This instance has rooms on, so phones can join an in-person game.
vi.mock("../../instance", async (original) => {
  const { instance } = await original<typeof import("../../instance")>();
  return { instance: { ...instance, rooms: { ...instance.rooms, online: "invite_only" } } };
});

const saves = vi.hoisted(() => vi.fn<(text: string, type: string, name: string) => void>());
vi.mock("../../shared/save", () => ({ save: saves, saveJson: vi.fn() }));

const bytes = readFileSync(
  resolve(import.meta.dirname, "../../../../../packages/engine/pkg/board_bg.wasm"),
);
const load = () => loadEngine(bytes);
const players = ["Ana", "Ben", "Cai", "Dee", "Eli"];
const room = "0123456789abcdef0123456789abcdef";

async function noViolations() {
  const results = await axe.run(document.body, { rules: { "color-contrast": { enabled: false } } });
  expect(results.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join()}`)).toEqual(
    [],
  );
}

/** A server that keeps one game's backup, and answers its check as `there` says. */
async function serving(code: string, there = true) {
  const engine = await load();
  const board = engine.start("werewolf", players.length, Math.floor(Date.now() / 1000));
  const keys = await keysOf(code);
  if (!keys) throw new Error("no keys");
  const sealed = await seal(keys.key, JSON.stringify({ board: board.save(), names: players }));
  const fetched = vi.fn((path: string, init?: RequestInit) => {
    if (path.endsWith("/restore/check"))
      return Promise.resolve(new Response(null, { status: there ? 204 : 404 }));
    if (path.endsWith("/restore")) return Promise.resolve(Response.json({ key: "new-key" }));
    if (init?.method === "PUT") return Promise.resolve(new Response(null, { status: 204 }));
    return Promise.resolve(new Response(sealed.slice(0), { status: 200 }));
  });
  vi.stubGlobal("fetch", fetched);
  return fetched;
}

/** Moves a game here by its link. */
async function moveHere(code: string) {
  window.location.hash = new URL(movingLink({ room, code })).hash;
  renderInApp(<InPersonScreen load={load} />);
  await screen.findByText(/This link moves a game to this device/);
  await noViolations();
  await userEvent.click(screen.getByRole("button", { name: "Carry on the game" }));
  await screen.findByRole("region", { name: "Players' phones" });
}

const moved = () => screen.findByRole("heading", { level: 1, name: "This game has moved" });

beforeEach(() => {
  localStorage.clear();
  saves.mockClear();
  FakeSocket.all = [];
  vi.stubGlobal("WebSocket", FakeSocket);
});
afterEach(() => {
  window.location.hash = "";
  vi.unstubAllGlobals();
});

describe("the link that moves a game", () => {
  it("holds the room and its code where no server is sent them", () => {
    const link = new URL(movingLink({ room, code: "ABCD-EF01" }));
    expect(link.pathname + link.search).toBe("/in-person");
    expect(arrivingIn(link.hash)).toEqual({ room, code: "ABCD-EF01" });
    expect(arrivingIn("#title")).toBeUndefined();
    expect(arrivingIn(`#move=${room}.`)).toBeUndefined();
  });
});

describe("moving a game between devices", () => {
  it("comes here by its link, once it's agreed to", async () => {
    const code = newCode();
    const fetched = await serving(code);
    await moveHere(code);
    expect(window.location.hash).toBe("");
    for (const [path, init] of fetched.mock.calls)
      expect(path + ((init?.body as string | undefined) ?? "")).not.toContain(code);
    await userEvent.click(screen.getByText("Move the game to another device"));
    expect(screen.getByLabelText("Link that moves the game")).toHaveValue(
      movingLink({ room, code }),
    );
    await noViolations();
  });

  it("stops here when another device takes it, and can be brought back", async () => {
    const code = newCode();
    await serving(code);
    await moveHere(code);
    act(() => latest().open());
    act(() => latest().say({ closed: { reason: "replaced" } }));
    await moved();
    expect(screen.queryByRole("region", { name: "Players' phones" })).toBeNull();
    await noViolations();
    await userEvent.click(screen.getByRole("button", { name: "Bring it back to this device" }));
    expect(await screen.findByRole("region", { name: "Players' phones" })).toBeVisible();
  });

  it.each([
    [true, "stops here if it was away when the game moved"],
    [false, "carries on here if its room is only gone"],
  ])("when the room is still there: %s, %s", async (there) => {
    const code = newCode();
    const fetched = await serving(code, there);
    await moveHere(code);
    act(() => latest().open());
    act(() => latest().say({ closed: { reason: "not-found" } }));
    await waitFor(() =>
      expect(fetched.mock.calls.some(([path]) => path.endsWith("/restore/check"))).toBe(true),
    );
    if (there) await moved();
    else expect(screen.getByText("Move the game to another device")).toBeInTheDocument();
  });

  it("goes by a file without a connection, and then stops here", async () => {
    const code = newCode();
    await serving(code);
    await moveHere(code);
    await userEvent.click(screen.getByText("Move the game to another device"));
    await userEvent.click(screen.getByRole("button", { name: "Save the game to a file" }));
    const [text = ""] = saves.mock.calls[0] ?? [];
    expect(JSON.parse(text)).toMatchObject({ names: players });
    // Whoever opens the file gets the game, and not the players' phones.
    expect(text).not.toContain(code);
    expect(text).not.toContain("new-key");
    await userEvent.click(screen.getByRole("button", { name: "It's open there, so stop it here" }));
    await moved();
    // Going on here as well takes a second press.
    await userEvent.click(
      screen.getByRole("button", { name: "Carry on from where this device got to" }),
    );
    expect(screen.getByRole("alert")).toHaveTextContent("the game goes on in both");
    await userEvent.click(screen.getByRole("button", { name: "Yes, carry on here" }));
    expect(await screen.findByText("Move the game to another device")).toBeVisible();
    // The other device has its phones now.
    expect(screen.queryByLabelText("Link that moves the game")).toBeNull();
  });

  it("opens a game from a file, and says when it can't", async () => {
    const engine = await load();
    const board = engine.start("werewolf", players.length, Math.floor(Date.now() / 1000));
    const text = JSON.stringify({ board: board.save(), names: players });
    renderInApp(<InPersonScreen load={load} />);
    const input = await screen.findByLabelText("Or open a game saved to a file");
    const file = (words: string) => new File([words], "game.json", { type: "application/json" });
    await userEvent.upload(input, file("not a game"));
    expect(await screen.findByRole("alert")).toHaveTextContent("isn't a saved game");
    await noViolations();
    await userEvent.upload(input, file(text));
    expect(await screen.findByRole("heading", { level: 1 })).toHaveTextContent("Setting up");
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
