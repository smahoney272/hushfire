import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { loadEngine } from "@hushfire/engine/board";
import { axeViolations } from "@hushfire/ui/testing";
import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { InPersonScreen } from "../in-person/InPersonScreen";
import { instance } from "../instance";
import { renderAt, renderInApp } from "../test/render";

// This instance has rooms on, and offers Low Tide as well as Folk Werewolf.
vi.mock("../instance", async (original) => {
  const { instance } = await original<typeof import("../instance")>();
  return {
    instance: {
      ...instance,
      rooms: { ...instance.rooms, online: "invite_only" },
      content: { ...instance.content, enabled_games: ["werewolf", "low-tide"] },
    },
  };
});

const bytes = readFileSync(
  resolve(import.meta.dirname, "../../../../packages/engine/pkg/board_bg.wasm"),
);

beforeEach(() => localStorage.clear());
afterEach(() => vi.unstubAllGlobals());

describe("choosing a game", () => {
  it("starts the game chosen at a real table, with its own sizes and words", async () => {
    const { container } = renderInApp(<InPersonScreen load={() => loadEngine(bytes)} />);
    const choice = await screen.findByRole("combobox", { name: "Which game?" });
    expect(choice).toHaveValue("werewolf");
    expect(choice).toHaveAccessibleDescription(/can't be changed/);
    const options = screen.getAllByRole("option").map((o) => o.textContent);
    expect(options).toEqual(["Folk Werewolf", "Low Tide"]);
    expect(await axeViolations(container)).toEqual([]);

    await userEvent.selectOptions(choice, "Low Tide");
    const names = screen.getByLabelText("Who's playing?");
    expect(names).toHaveAccessibleDescription(/5 to 10 players/);
    await userEvent.type(names, "Ana\nBen\nCai\nDee\nEli\nFay\nGus");
    await userEvent.click(screen.getByRole("button", { name: "Start the game" }));
    await userEvent.click(await screen.findByText("Choose roles by hand"));
    const ana = screen.getByRole("group", { name: "Choose Ana's role" });
    expect(ana).toHaveTextContent("Corpse-candle");
    expect(ana).not.toHaveTextContent("Seer");
  });

  it("offers what the operator leaves on, once the server answers", async () => {
    const { rooms, safety } = instance;
    let answer: (response: Response) => void = () => undefined;
    const asked = new Promise<Response>((resolve) => (answer = resolve));
    vi.stubGlobal("fetch", () => asked);
    renderInApp(<InPersonScreen load={() => loadEngine(bytes)} />);
    // Until then, and offline, it's what the app was built with.
    expect(await screen.findByRole("combobox", { name: "Which game?" })).toHaveValue("werewolf");
    answer(Response.json({ rooms, safety, content: { enabled_games: ["low-tide"] } }));
    await waitFor(() => expect(screen.queryByLabelText("Which game?")).toBeNull());
    const names = screen.getByLabelText("Who's playing?");
    expect(names).toHaveAccessibleDescription(/5 to 10 players/);
    await userEvent.type(names, "Ana\nBen\nCai\nDee\nEli\nFay\nGus");
    await userEvent.click(screen.getByRole("button", { name: "Start the game" }));
    await userEvent.click(await screen.findByText("Choose roles by hand"));
    const ana = screen.getByRole("group", { name: "Choose Ana's role" });
    expect(ana).toHaveTextContent("Corpse-candle");
  });

  it("opens a room for the game chosen", async () => {
    const fetched = vi.fn<(path: string, init: RequestInit) => Promise<Response>>((path) =>
      Promise.resolve(
        path === "/api/rooms"
          ? Response.json({ room: "0".repeat(32), key: "k" }, { status: 201 })
          : new Response(null, { status: 401 }),
      ),
    );
    vi.stubGlobal("fetch", fetched);
    const { container } = await renderAt("/online");
    await userEvent.selectOptions(screen.getByLabelText("Month"), "April");
    await userEvent.type(screen.getByLabelText("Year"), "1990");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    const choice = await screen.findByRole("combobox", { name: "Which game?" });
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.selectOptions(choice, "Low Tide");
    await userEvent.type(screen.getByLabelText("Your name"), "Nia");
    await userEvent.click(screen.getByRole("button", { name: "Open a room" }));
    // The app also asks, when it opens, who's signed in.
    const opened = fetched.mock.calls.find(([path]) => path === "/api/rooms");
    const body = JSON.parse(opened?.[1].body as string) as { game: string };
    expect(body.game).toBe("low-tide");
  });
});
