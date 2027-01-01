import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { TemplateRan } from "../directory/generated/protocol";
import type { YourGame } from "../spaces/generated/protocol";
import { renderAt } from "../test/render";

const now = Math.floor(Date.now() / 1000);
const ran = (ago: number, more: Partial<YourGame> = {}): YourGame => ({
  id: `g${ago}`,
  game: "werewolf",
  pack: null,
  modifiers: [],
  setup: null,
  players: 7,
  narrated: true,
  started_at: now - ago * 86_400,
  minutes: 40,
  sides: ["village"],
  drawn: false,
  ended: null,
  recap: true,
  with: [0],
  ...more,
});
let games: YourGame[];
let templates: TemplateRan[];

beforeEach(() => {
  games = [];
  templates = [];
  vi.stubGlobal("fetch", (path: string) =>
    Promise.resolve(
      path === "/api/account/games"
        ? Response.json({ keeps: true, games, people: ["Bo", "Cai"] })
        : path === "/api/account/kudos"
          ? Response.json([{ kind: "great-narrator", count: 4 }])
          : path === "/api/account/templates"
            ? Response.json(templates)
            : new Response(null, { status: 401 }),
    ),
  );
});
afterEach(() => {
  vi.unstubAllGlobals();
});

const part = (name: string) =>
  within(screen.getByRole("heading", { name }).closest("section") as HTMLElement);

it("says how each setup came out, how big the games were and who came back", async () => {
  games = [
    ...[1, 2, 3, 4].map((ago) => ran(ago)),
    ran(5, { sides: ["werewolves"], players: 12 }),
    ran(6, { sides: [], drawn: true, setup: "No seer", with: [1] }),
    ran(7, { ended: { role: "seer", side: "village", won: true } }),
  ];
  const { container } = await renderAt("/you/games/ran");
  expect(await screen.findByText("You've run 6 games, over 6 evenings.")).toBeVisible();
  expect(part("Folk Werewolf").getByText("4 of 5 (80%)")).toBeVisible();
  // One game says nothing about how often it happens, so there's no rate and no bar.
  const few = part("No seer, in Folk Werewolf").getByRole("listitem");
  expect(few).toHaveTextContent("Nobody won1 of 1");
  expect(few.querySelector(".history__bar")).toBeNull();
  expect(part("How many played").getByText("12 players").closest("li")).toHaveTextContent("1 game");
  const back = part("Who came back").getAllByRole("listitem");
  expect(back.map((each) => each.textContent)).toEqual(["Bo5 games"]);
  expect(await screen.findByText(/^4 people have thanked you/)).toBeVisible();
  expect(await axeViolations(container)).toEqual([]);
});

it("is found from their games once they've run one", async () => {
  games = [ran(1)];
  await renderAt("/you/games");
  await userEvent.click(await screen.findByRole("link", { name: "Games you've run" }));
  expect(await screen.findByRole("heading", { level: 1, name: "Games you've run" })).toBeVisible();
});

it("says so when they've run none", async () => {
  await renderAt("/you/games/ran");
  expect(await screen.findByText(/^You haven't run a game here yet/)).toBeVisible();
});

it("says how the games listed from each template went", async () => {
  templates = [
    {
      name: "Tuesdays",
      game: "werewolf",
      pack: null,
      listed: 6,
      seats: 60,
      taken: 45,
      came: 36,
      gave_up: 4,
      absent: 0,
      decided: 5,
      won: [
        { side: "village", games: 4 },
        { side: null, games: 1 },
      ],
    },
    {
      ...{ name: "New", game: "low-tide", pack: null, listed: 1, seats: 4, taken: 0 },
      ...{ came: 0, gave_up: 0, absent: 0, decided: 0, won: [] },
    },
  ];
  const { container } = await renderAt("/you/games/ran");
  const heading = await screen.findByRole("heading", { name: "Tuesdays, in Folk Werewolf" });
  const all = within(heading.closest("section") as HTMLElement).getAllByRole("listitem");
  expect(all.map((each) => each.textContent)).toEqual([
    "Chairs taken45 of 60 (75%)",
    "Came36 of 40 (90%)",
    "Gave up their chair late4 of 40 (10%)",
    "Didn't come0 of 40 (0%)",
    "The village4 of 5 (80%)",
    "Nobody won1 of 5 (20%)",
  ]);
  const fresh = part("New, in Low Tide").getAllByRole("listitem");
  expect(fresh.map((each) => each.textContent)).toEqual(["Chairs taken0 of 4"]);
  expect(await axeViolations(container)).toEqual([]);
});
