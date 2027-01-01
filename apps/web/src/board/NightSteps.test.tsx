import type { Checklist } from "@hushfire/engine";
import type { Action } from "@hushfire/engine/board";
import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import type { BoardTools } from "./NarratorBoard";
import { NightSteps } from "./NightSteps";
import { createWording } from "../game/wording";

const night: Checklist = {
  slots: [{ roles: [], planning: true, state: "open" }],
  awake: [],
  automation: { plans: false, deaths: "told" },
};

function show(checklist: Checklist) {
  const act = vi.fn<(action: Action) => void>();
  const tools = {
    players: "here",
    act,
    seatName: String,
    wording: createWording(String, "werewolf"),
  };
  renderInApp(<NightSteps night={checklist} tools={tools as unknown as BoardTools} />);
  return act;
}

it("lets the Narrator say what the night leaves to them", async () => {
  const act = show(night);
  await userEvent.click(screen.getByText("What the night leaves to you"));
  const plans = screen.getByRole("checkbox", { name: "Prepare each night first" });
  expect(plans).toHaveAccessibleDescription(/before anyone wakes/);
  await userEvent.click(plans);
  expect(act).toHaveBeenLastCalledWith({ "set-night": { plans: true } });
  const deaths = screen.getByRole("combobox", { name: "Telling everyone who died" });
  expect(deaths).toHaveValue("told");
  await userEvent.selectOptions(deaths, "At dawn, once you've looked");
  expect(act).toHaveBeenLastCalledWith({ "set-night": { deaths: "checked" } });
  expect(await axeViolations(document.body)).toEqual([]);
});

it("has nothing to say where the rules run the game", () => {
  show({ slots: night.slots, awake: [] });
  expect(screen.queryByText("What the night leaves to you")).toBeNull();
});
