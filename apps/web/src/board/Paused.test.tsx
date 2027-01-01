import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { Paused } from "./Paused";

const table = { status: "playing" as const, seats: [], roles: [], deadlines: [] };

it("pauses and carries on, for whoever runs the game", async () => {
  const onPause = vi.fn<(pause: boolean) => void>();
  const { rerender } = renderInApp(
    <main>
      <Paused table={table} onPause={onPause} />
    </main>,
  );
  await userEvent.click(screen.getByRole("button", { name: "Pause the game" }));
  expect(onPause).toHaveBeenLastCalledWith(true);
  rerender(
    <main>
      <Paused table={{ ...table, paused: "asked" }} onPause={onPause} />
    </main>,
  );
  expect(screen.getByText(/You can still correct things/)).toBeVisible();
  expect(await axeViolations(document.body)).toEqual([]);
  await userEvent.click(screen.getByRole("button", { name: "Carry on" }));
  expect(onPause).toHaveBeenLastCalledWith(false);
});

it("isn't there before the game or after it, and offers a player nothing", () => {
  const { rerender } = renderInApp(
    <Paused table={{ ...table, status: "ended", paused: "asked" }} onPause={vi.fn()} />,
  );
  expect(screen.queryByRole("button")).toBeNull();
  rerender(<Paused table={table} />);
  expect(screen.queryByRole("button")).toBeNull();
});
