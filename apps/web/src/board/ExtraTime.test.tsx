import { expect, it, vi } from "vitest";
import type { Action } from "@hushfire/engine/board";
import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { renderInApp } from "../test/render";
import { ExtraTime } from "./ExtraTime";

it("shows what a player has now, and changes it", async () => {
  const act = vi.fn<(action: Action) => void>();
  renderInApp(<ExtraTime players={[{ seat: 2, name: "Cai", now: 50 }]} act={act} />);
  const amount = screen.getByLabelText("Extra time for Cai");
  expect(amount).toHaveDisplayValue("Half as long again");
  await userEvent.selectOptions(amount, "Twice as long");
  await userEvent.click(screen.getByRole("button", { name: "Set extra time" }));
  expect(act).toHaveBeenCalledWith({ "extra-time": { seat: 2, percent: 100 } });
  expect(screen.getByText("Cai has been told.")).toBeVisible();
  expect(await axeViolations(document.body)).toEqual([]);
});

it("asks who it's for when there are several", async () => {
  const act = vi.fn<(action: Action) => void>();
  const players = [
    { seat: 0, name: "Ana" },
    { seat: 1, name: "Ben" },
  ];
  renderInApp(<ExtraTime players={players} act={act} />);
  expect(screen.getByRole("button", { name: "Set extra time" })).toBeDisabled();
  await userEvent.selectOptions(screen.getByLabelText("Who needs extra time?"), "Ben");
  await userEvent.selectOptions(screen.getByLabelText("How long"), "Ten times as long");
  await userEvent.click(screen.getByRole("button", { name: "Set extra time" }));
  expect(act).toHaveBeenCalledWith({ "extra-time": { seat: 1, percent: 900 } });
});
