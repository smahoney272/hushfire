import type { Checklist } from "@hushfire/engine";
import type { Action } from "@hushfire/engine/board";
import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { ChangeNight } from "./ChangeNight";

const slot = (role: string, state: "done" | "open" | "to-come") => ({
  roles: [role],
  planning: false,
  state,
});

function show(slots: Checklist["slots"]) {
  const act = vi.fn<(action: Action) => void>();
  renderInApp(
    <ChangeNight night={{ slots, awake: [] }} names={(roles) => roles.join()} act={act} />,
  );
  return act;
}

const night = [
  slot("protector", "done"),
  slot("wolf", "open"),
  slot("seer", "to-come"),
  slot("wise woman", "to-come"),
];

it("moves a step earlier or skips it, by its number now", async () => {
  const act = show(night);
  await userEvent.click(screen.getByText("Change what's left of tonight"));
  expect(screen.queryByRole("button", { name: "Move earlier: seer" })).toBeNull();
  await userEvent.click(screen.getByRole("button", { name: "Move earlier: wise woman" }));
  expect(act).toHaveBeenLastCalledWith({ "change-night": { slot: 1, order: [3, 2] } });
  await userEvent.click(screen.getByRole("button", { name: "Skip tonight: seer" }));
  expect(act).toHaveBeenLastCalledWith({ "change-night": { slot: 1, order: [3] } });
  expect(await axeViolations(document.body)).toEqual([]);
});

it("has nothing to change on the last step", () => {
  show(night.slice(0, 2));
  expect(screen.queryByText("Change what's left of tonight")).toBeNull();
});
