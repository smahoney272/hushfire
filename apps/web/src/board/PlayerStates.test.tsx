import type { FactValue, Seat } from "@hushfire/engine";
import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { statesInWords } from "../game/states";
import { createWording } from "../game/wording";
import { renderInApp } from "../test/render";
import type { BoardTools } from "./NarratorBoard";
import { PlayerStates } from "./PlayerStates";

const wording = createWording(() => "Cai", "werewolf");
const state = (id: string, on: boolean): FactValue => ({
  fact: `state-${id}`,
  value: { "yes-no": on },
});
const cai = (...revealed: FactValue[]): Seat => ({ seat: 1, alive: true, badges: [], revealed });

describe("what a player can't do for now", () => {
  it("is in words beside their name, only while it lasts", () => {
    const seat = cai(state("silenced", true), state("voteless", false), {
      fact: "role",
      value: { name: "seer" },
    });
    expect(statesInWords(seat, wording)).toEqual(["Silenced"]);
  });

  it("is changed by the Narrator by keyboard, one state at a time", async () => {
    const act = vi.fn();
    const tools: BoardTools = {
      game: "werewolf",
      players: "here",
      where: () => "here",
      wording,
      seatName: () => "Cai",
      act,
      names: ["Cai"],
      dropIns: [],
      teams: [],
      hints: true,
      show: vi.fn(),
    };
    renderInApp(<PlayerStates seat={cai(state("silenced", true))} tools={tools} />);
    expect(screen.getByRole("group", { name: "What Cai can't do for now" })).toBeVisible();
    const silenced = screen.getByRole("checkbox", { name: "Silenced" });
    expect(silenced).toBeChecked();
    expect(silenced).toHaveAccessibleDescription(/Can't write/);
    expect(await axeViolations(document.body)).toEqual([]);
    silenced.focus();
    await userEvent.keyboard(" ");
    await userEvent.click(screen.getByRole("checkbox", { name: "Can't vote" }));
    expect(act.mock.calls).toEqual([
      [{ "set-state": { seat: 1, state: "silenced", on: false } }],
      [{ "set-state": { seat: 1, state: "voteless", on: true } }],
    ]);
  });
});
