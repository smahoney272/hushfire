import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { loadEngine } from "@hushfire/engine/board";
import { axeViolations } from "@hushfire/ui/testing";
import { act, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { renderInApp } from "../../test/render";
import { InPersonScreen } from "../InPersonScreen";
import { TableDisplay } from "./TableDisplay";

const bytes = readFileSync(
  resolve(import.meta.dirname, "../../../../../packages/engine/pkg/board_bg.wasm"),
);
const load = () => loadEngine(bytes);
const players = ["Ana", "Ben", "Cai", "Dee", "Eli"];
const roles = ["Werewolf", "Seer", "Protector", "Hunter", "Villager"];

/** Everything sent between windows, as it was copied. */
let sent: unknown[] = [];

/** Each table the display was sent. */
const tablesSent = () =>
  sent.flatMap((message) => {
    if (typeof message === "string") return [];
    const { table } = message as { table: { view: object } | null };
    return table ? [table] : [];
  });

/** The browser's channel between windows, which jsdom doesn't have. */
class Channel {
  static open = new Set<Channel>();
  onmessage: ((event: { data: unknown }) => void) | null = null;
  addEventListener = vi.fn();
  removeEventListener = vi.fn();
  constructor(readonly name: string) {
    Channel.open.add(this);
  }
  postMessage(message: unknown) {
    const data: unknown = structuredClone(message);
    if (this.name.includes("display")) sent.push(data);
    for (const other of Channel.open) {
      if (other === this || other.name !== this.name) continue;
      queueMicrotask(() => act(() => other.onmessage?.({ data })));
    }
  }
  close() {
    Channel.open.delete(this);
  }
}

beforeEach(() => {
  sent = [];
  Channel.open.clear();
  localStorage.clear();
  vi.stubGlobal("BroadcastChannel", Channel);
});
afterEach(() => vi.unstubAllGlobals());

async function start() {
  const board = renderInApp(<InPersonScreen load={load} />);
  await userEvent.type(await screen.findByLabelText("Who's playing?"), players.join("\n"));
  await userEvent.click(screen.getByRole("button", { name: "Start the game" }));
  return { board, narrator: within(board.container) };
}

/** Deals the roles in the order they're listed, and reports what the display was sent. */
async function deal(order: string[]) {
  const { board, narrator } = await start();
  const display = renderInApp(<TableDisplay />);
  await within(display.container).findByRole("heading", { level: 1, name: /Setting up/ });
  await userEvent.click(narrator.getByText("Choose roles by hand"));
  for (const [i, name] of players.entries()) {
    const ask = within(narrator.getByRole("group", { name: `Choose ${name}'s role` }));
    await userEvent.click(ask.getByRole("button", { name: order[i] ?? "" }));
    await userEvent.click(ask.getByRole("button", { name: "Confirm" }));
  }
  await userEvent.click(narrator.getByRole("button", { name: "Show everyone their role" }));
  return { board, display, narrator };
}

describe("the table for everyone", () => {
  it("waits until there's a board to follow", async () => {
    renderInApp(<TableDisplay />);
    expect(screen.getByText(/^Waiting for the Narrator's board/)).toBeVisible();
    expect(await axeViolations(document.body)).toEqual([]);
  });

  it("is sent no table until it's opened", async () => {
    await start();
    expect(sent.filter((message) => message !== "board")).toEqual([]);
  });

  it("follows the board, and stops when the board closes", async () => {
    const { board, display } = await deal(roles);
    const table = within(display.container);
    for (const name of players) expect(table.getAllByText(name)[0]).toBeVisible();
    board.unmount();
    expect(await table.findByText(/^Waiting for the Narrator's board/)).toBeVisible();
  });

  it("isn't answered by a board whose window is closing", async () => {
    const { board } = await start();
    const display = within(renderInApp(<TableDisplay />).container);
    await display.findByRole("heading", { level: 1, name: /Setting up/ });
    // The window hears the display ask once more before it's gone.
    act(() => void window.dispatchEvent(new Event("pagehide")));
    await act(() => new Promise((later) => setTimeout(later, 20)));
    expect(display.getByText(/^Waiting for the Narrator's board/)).toBeInTheDocument();
    // It may only have been put aside, and come back.
    act(() => void window.dispatchEvent(new Event("pageshow")));
    await display.findByRole("heading", { level: 1, name: /Setting up/ });
    board.unmount();
  });

  it("is sent the same whoever has which role, and nothing any player was told", async () => {
    // The seed is all that chance goes by, so with one seed only the deal differs.
    vi.spyOn(crypto, "getRandomValues").mockImplementation((array) => array);
    const first = await deal(roles);
    const one = tablesSent();
    first.board.unmount();
    first.display.unmount();
    localStorage.clear();
    Channel.open.clear();
    sent = [];
    await deal([...roles].reverse());
    const other = tablesSent();
    expect(one.length).toBeGreaterThan(5);
    expect(other).toEqual(one);
    const views = [...one, ...other].map(({ view }) => view);
    for (const view of views) expect(Object.keys(view)).toEqual(["table"]);
  });
});
