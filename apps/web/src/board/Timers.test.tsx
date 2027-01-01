import type { PhaseTiming } from "@hushfire/engine";
import type { Action } from "@hushfire/engine/board";
import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import type { Wording } from "../game/wording";
import { renderInApp } from "../test/render";
import { Timers } from "./Timers";

const limits = { least: 30, most: 600, usual: 90 };
const timers: PhaseTiming[] = [
  { phase: "night", timing: { seconds: null, then: "go-on" }, from: "pack", ...limits },
  { phase: "voting", timing: { seconds: 60, then: "go-on" }, from: "game", ...limits },
];
const wording = { name: (_: string, name: string) => name } as Wording;

function shown(all = timers) {
  const act = vi.fn<(action: Action) => void>();
  renderInApp(<Timers timers={all} wording={wording} act={act} />);
  return act;
}

it("sets every timer at once with a preset", async () => {
  const act = shown();
  await userEvent.click(screen.getByRole("button", { name: "Narrator assisted" }));
  expect(act).toHaveBeenLastCalledWith({
    "set-timers": {
      timers: { night: { seconds: 90, then: "wait" }, voting: { seconds: 60, then: "wait" } },
    },
  });
  await userEvent.click(screen.getByRole("button", { name: "Fully manual" }));
  expect(act).toHaveBeenLastCalledWith({
    "set-timers": {
      timers: { night: { seconds: null, then: "wait" }, voting: { seconds: null, then: "wait" } },
    },
  });
  expect(await axeViolations(document.body)).toEqual([]);
});

it("says which preset is in force, if one is", () => {
  shown(timers.slice(1));
  expect(screen.getByRole("button", { name: "Fully automated" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  expect(screen.getByRole("button", { name: "Fully manual" })).toHaveAttribute(
    "aria-pressed",
    "false",
  );
});

it("changes one phase, within the game's limits, and says where each timer comes from", async () => {
  const act = shown();
  expect(
    within(screen.getByRole("group", { name: "night" })).getByText(/game's own/),
  ).toBeVisible();
  const voting = within(screen.getByRole("group", { name: "voting" }));
  expect(voting.getByText(/during this game/)).toBeVisible();
  const seconds = voting.getByRole("textbox", { name: "Seconds" });
  await userEvent.clear(seconds);
  await userEvent.type(seconds, "10");
  await userEvent.click(voting.getByRole("button", { name: "Save voting" }));
  expect(voting.getByRole("alert")).toHaveTextContent("From 30 to 600 seconds");
  expect(act).not.toHaveBeenCalled();
  await userEvent.clear(seconds);
  await userEvent.type(seconds, "120");
  await userEvent.selectOptions(voting.getByRole("combobox"), "Wait for you");
  await userEvent.click(voting.getByRole("button", { name: "Save voting" }));
  expect(act).toHaveBeenLastCalledWith({
    "set-timers": { timers: { voting: { seconds: 120, then: "wait" } } },
  });
});
