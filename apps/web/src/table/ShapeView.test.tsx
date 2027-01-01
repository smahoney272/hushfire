import type * as Games from "@hushfire/engine/games";
import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import type { TableSeat } from "./model";
import { TableViews } from "./TableViews";

vi.mock("@hushfire/engine/games", async (load) => {
  const games = await load<typeof Games>();
  const shaped = (["row", "cards", "sides"] as const).map((table) => ({
    ...games.builtInGames[0],
    id: table,
    table,
  }));
  return { ...games, builtInGames: [...games.builtInGames, ...shaped] };
});

const seats: TableSeat[] = [0, 1, 2, 3, 4].map((n) => ({
  seat: n,
  name: `Player ${n + 1}`,
  state: n === 1 ? "dead" : "alive",
  status: n === 1 ? "Dead" : "Alive",
}));

describe("a table's shape", () => {
  it.each([
    ["row", "Row"],
    ["cards", "Cards"],
    ["sides", "Two sides"],
  ])("can be %s, with everyone in the same order as the list", async (game, name) => {
    renderInApp(<TableViews model={{ seats, you: 0 }} game={game} />);
    expect(screen.getByRole("button", { name })).toHaveAttribute("aria-pressed", "true");
    expect(screen.queryByRole("button", { name: "Circle" })).toBeNull();
    const list = () => screen.getByRole("list", { name: "Seats, clockwise from you" });
    const order = () =>
      within(list())
        .getAllByRole("button")
        .map((seat) => /Player \d/.exec(seat.textContent)?.[0]);
    const shaped = order();
    expect(shaped).toEqual(seats.map((s) => s.name));
    expect(await axeViolations(document.body)).toEqual([]);
    await userEvent.click(within(list()).getByRole("button", { name: /^Player 3/ }));
    expect(screen.getByRole("region", { name: "Around Player 3" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "List" }));
    expect(order()).toEqual(shaped);
  });

  it("puts the last player across from the first with two sides", () => {
    renderInApp(<TableViews model={{ seats, you: 0 }} game="sides" />);
    const places = screen
      .getAllByRole("listitem")
      .map(({ style }) => [style.gridColumn, style.gridRow]);
    expect(places).toEqual([
      ["1", "1"],
      ["1", "2"],
      ["1", "3"],
      ["2", "2"],
      ["2", "1"],
    ]);
  });

  it("is a circle for a game this app doesn't know", () => {
    renderInApp(<TableViews model={{ seats }} game="unheard-of" />);
    expect(screen.getByRole("button", { name: "Circle" })).toBeVisible();
  });
});
