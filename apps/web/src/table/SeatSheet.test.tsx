import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { mockMedia, renderInApp } from "../test/render";
import type { TableSeat } from "./model";
import { TableViews } from "./TableViews";

const seats: TableSeat[] = [0, 1, 2, 3].map((n) => ({
  seat: n,
  name: `Player ${n + 1}`,
  state: "alive",
  status: "Alive",
  ...(n === 2 ? { pronouns: "she/her" } : {}),
}));

const table = () =>
  renderInApp(
    <>
      <TableViews
        model={{ seats, you: 0 }}
        selected={0}
        detail={({ name }) => <button type="button">Nominate {name}</button>}
      />
      <button type="button">After the table</button>
    </>,
  );

const tap = (name: RegExp) => userEvent.click(screen.getByRole("button", { name }));

describe("a player's sheet, on a phone", () => {
  beforeEach(() => {
    mockMedia(["(max-width: 699px)"]);
  });

  it("opens over the table when they're tapped, and gives the focus back", async () => {
    table();
    // Your own seat is chosen from the start, which opens nothing.
    expect(screen.queryByRole("dialog")).toBeNull();
    await tap(/^Player 3/);
    const sheet = screen.getByRole("dialog", { name: "Player 3" });
    expect(within(sheet).getByRole("heading", { name: "Player 3" })).toHaveFocus();
    expect(within(sheet).getByText("she/her · Alive")).toBeVisible();
    expect(within(sheet).getByRole("button", { name: "Nominate Player 3" })).toBeVisible();
    expect(within(sheet).getByRole("region", { name: "Around Player 3" })).toBeVisible();
    expect(await axeViolations(document.body)).toEqual([]);
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("button", { name: /^Player 3/ })).toHaveFocus();
    // The same player opens again.
    await tap(/^Player 3/);
    await tap(/^Close$/);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("button", { name: /^Player 3/ })).toHaveFocus();
  });

  it("never covers what someone has moved to", async () => {
    table();
    await tap(/^Player 3/);
    await tap(/^Player 4/);
    expect(screen.getAllByRole("dialog")).toHaveLength(1);
    expect(screen.getByRole("dialog", { name: "Player 4" })).toBeVisible();
    await tap(/^After the table$/);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("button", { name: "After the table" })).toHaveFocus();
  });
});

describe("a player's sheet, on anything wider", () => {
  it("stays part of the page", async () => {
    table();
    await tap(/^Player 3/);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("button", { name: "Nominate Player 3" })).toBeVisible();
  });
});
