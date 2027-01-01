import { axeViolations } from "@hushfire/ui/testing";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { YourGame, YourGames } from "../spaces/generated/protocol";
import { renderAt } from "../test/render";

const day = 86_400;
const now = Math.floor(Date.now() / 1000);
const game = (ago: number, more: Partial<YourGame> = {}): YourGame => ({
  id: `g${ago}`,
  game: "werewolf",
  pack: null,
  modifiers: [],
  setup: null,
  players: 7,
  narrated: true,
  started_at: now - ago * day,
  minutes: 40,
  sides: ["village"],
  drawn: false,
  ended: { role: "seer", side: "village", won: ago % 2 === 0 },
  recap: true,
  with: [0],
  ...more,
});

let own: YourGames;
let sent: unknown[];
let status: number;

beforeEach(() => {
  own = { keeps: true, games: [], people: [] };
  sent = [];
  status = 200;
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    if (path === "/api/account/games" && init?.method !== "POST") {
      return Promise.resolve(
        status === 200 ? Response.json(own) : Response.json({ reason: "signed-out" }, { status }),
      );
    }
    if (path.startsWith("/api/account/games")) {
      sent.push([path, JSON.parse(init?.body as string)]);
      return Promise.resolve(new Response(null, { status: 204 }));
    }
    return Promise.resolve(new Response(null, { status: 401 }));
  });
});
afterEach(() => vi.unstubAllGlobals());

const part = (name: string) =>
  within(screen.getByRole("heading", { name }).closest("section") as HTMLElement);

describe("your games", () => {
  it("says it all in a sentence, then each number in words", async () => {
    const wolf = { role: "werewolf", side: "werewolves", won: true };
    own.games = [
      ...[1, 2, 3, 4, 5].map((ago) => game(ago)),
      game(6, { ended: wolf, setup: "No seer", with: [0, 1] }),
      game(7, { ended: null }),
    ];
    own.people = ["Bo", "Cai"];
    const { container } = await renderAt("/you/games");
    expect(
      await screen.findByText(
        "You've played 6 games and run 1 game, over 7 evenings. Your most common role is Seer, 5 times.",
      ),
    ).toBeVisible();
    const sides = part("How each side did with you on it");
    expect(sides.getByText("Won 2 of 5 (40%)")).toBeVisible();
    // Too few for a rate, so there's no bar to misread either.
    const few = sides.getByText("1 game so far").closest("li");
    expect(few?.querySelector(".history__bar")).toBeNull();
    expect(part("Setups you've played").getByText("No seer")).toBeVisible();
    const people = part("Who you've played with").getAllByRole("listitem");
    expect(people.map((each) => each.textContent)).toEqual(["Bo7 games", "Cai1 game"]);
    expect(await axeViolations(container)).toEqual([]);
  });

  it("looks at one game, or only those lately", async () => {
    own.games = [game(1), game(200, { game: "low-tide", ended: null }), game(500)];
    await renderAt("/you/games");
    await userEvent.selectOptions(await screen.findByLabelText("When"), "The last year");
    expect(screen.getByText(/^You've played 1 game and run 1 game/)).toBeVisible();
    await userEvent.selectOptions(screen.getByLabelText("Game"), "Low Tide");
    expect(screen.getByText("You've run 1 game, over 1 evening.")).toBeVisible();
    await userEvent.selectOptions(screen.getByLabelText("When"), "The last three months");
    expect(screen.getByText("You've no games like that.")).toBeVisible();
  });

  it("takes them out of one game", async () => {
    own.games = [game(1), game(2)];
    await renderAt("/you/games");
    const [first] = await screen.findAllByRole("button", { name: /^Take me out of Folk Werewolf/ });
    own = { ...own, games: own.games.slice(1) };
    await userEvent.click(first as HTMLElement);
    expect(sent).toEqual([["/api/account/games/g1/leave", {}]]);
    await waitFor(() =>
      expect(screen.getAllByRole("button", { name: /^Take me out/ })).toHaveLength(1),
    );
    expect(screen.getByRole("heading", { level: 1 })).toHaveFocus();
  });

  it("stops keeping them only when they're sure, and starts again", async () => {
    own.games = [game(1)];
    await renderAt("/you/games");
    await userEvent.click(await screen.findByRole("button", { name: "Stop keeping my games" }));
    expect(sent).toEqual([]);
    own = { keeps: false, games: [], people: [] };
    await userEvent.click(screen.getByRole("button", { name: "Take me out of them all" }));
    await userEvent.click(await screen.findByRole("button", { name: "Keep my games from now on" }));
    expect(sent).toEqual([
      ["/api/account/games", { keeps: false }],
      ["/api/account/games", { keeps: true }],
    ]);
  });

  it("says why there's nothing there, or that they have to sign in", async () => {
    const first = await renderAt("/you/games");
    expect(await screen.findByText(/^There's nothing here yet\./)).toBeVisible();
    expect(await axeViolations(first.container)).toEqual([]);
    first.unmount();
    status = 401;
    await renderAt("/you/games");
    expect(await screen.findByRole("alert")).toBeVisible();
    expect(screen.queryByRole("button", { name: "Stop keeping my games" })).toBeNull();
  });
});
