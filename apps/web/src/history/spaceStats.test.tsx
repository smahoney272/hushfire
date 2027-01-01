import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { SpaceStats } from "../spaces/generated/protocol";
import { renderAt } from "../test/render";

const few: SpaceStats = {
  weeks: [3, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  games: [
    { game: "werewolf", pack: null, setup: null, games: 3 },
    { game: "low-tide", pack: null, setup: "Slack water", games: 1 },
  ],
  members: 14,
  joined: 2,
  active: null,
  turnout: null,
};
let stats: SpaceStats | undefined;

beforeEach(() => {
  stats = few;
  vi.stubGlobal("fetch", () =>
    Promise.resolve(
      stats ? Response.json(stats) : Response.json({ reason: "not-allowed" }, { status: 403 }),
    ),
  );
});
afterEach(() => {
  vi.unstubAllGlobals();
});

const part = async (name: string) => {
  const heading = await screen.findByRole("heading", { name });
  return within(heading.closest("section") as HTMLElement);
};

it("says what a space's games add up to, and when there's too little to say", async () => {
  const { container } = await renderAt("/spaces/s1/stats");
  const weeks = (await part("Games each week")).getAllByRole("listitem");
  expect(weeks).toHaveLength(12);
  expect(weeks[0]).toHaveTextContent("The last 7 days3 games");
  expect(weeks[2]).toHaveTextContent("2 weeks ago1 game");
  const games = await part("Played most in the last 12 weeks");
  expect(games.getByText("Slack water, in Low Tide")).toBeVisible();
  expect(screen.getByText("14 people are here.")).toBeVisible();
  expect(screen.getByText(/^Fewer than five of them/)).toBeVisible();
  expect(screen.getByText("There have been too few listed games to say.")).toBeVisible();
  expect(await axeViolations(container)).toEqual([]);
});

it("says how many came once there were enough seats", async () => {
  stats = { ...few, active: 9, turnout: { came: 16, gave_up: 1, absent: 3 } };
  await renderAt("/spaces/s1/stats");
  const turnout = await part("Coming to listed games in the last 12 weeks");
  expect(turnout.getByText("16 of 20 (80%)")).toBeVisible();
  expect(turnout.getByText("3 of 20 (15%)")).toBeVisible();
  expect(screen.getByText("9 of them were in a game here in the last 30 days.")).toBeVisible();
});

it("tells anyone else that it isn't theirs to see", async () => {
  stats = undefined;
  const { container } = await renderAt("/spaces/s1/stats");
  expect(await screen.findByRole("alert")).toBeVisible();
  expect(await axeViolations(container)).toEqual([]);
});
