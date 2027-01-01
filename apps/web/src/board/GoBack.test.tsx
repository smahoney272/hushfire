import type { Line, WentBack } from "@hushfire/engine";
import type { Action } from "@hushfire/engine/board";
import { axeViolations } from "@hushfire/ui/testing";
import { act as doing, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { expect, it, vi } from "vitest";
import { createWording } from "../game/wording";
import { renderInApp } from "../test/render";
import { GoBack } from "./GoBack";

const names = ["Ana", "Bo"];
const seatName = (seat: number) => names[seat] ?? "";
const say = (key: string) => ({ key, details: {} });
const lines: Line[] = [
  { text: say("start-game"), to: [], step: 1 },
  { text: say("rewound"), to: [] },
  { text: say("chain-stopped"), to: [1], step: 4 },
  { text: say("edited-fact"), to: [], step: 4 },
  { text: say("edited-appearance-fact"), to: [], step: 6 },
];

function show(more: { back?: WentBack; canUndo?: boolean } = {}) {
  const act = vi.fn<(action: Action) => void>();
  let refuse: (why: string) => void = () => undefined;
  function Board() {
    const [refused, setRefused] = useState<string>();
    refuse = setRefused;
    return (
      <>
        <h2>Now</h2>
        <GoBack
          lines={lines}
          back={more.back}
          canUndo={more.canUndo ?? true}
          refused={refused}
          tools={{
            players: "online",
            where: () => "online",
            wording: createWording(seatName),
            seatName,
            act,
            names,
            dropIns: [],
            teams: [],
            hints: true,
            show: vi.fn(),
          }}
        />
      </>
    );
  }
  renderInApp(<Board />);
  return {
    act,
    refuse: (why: string) => {
      doing(() => {
        refuse(why);
      });
    },
  };
}

it("goes back to an earlier step, and asks again when that undoes a death", async () => {
  const { act, refuse } = show();
  await userEvent.click(screen.getByText("Go back further"));
  const where = screen.getByLabelText("Go back to just before");
  // The last step has the button above, and a correction can't be gone back to.
  expect(within(where).getAllByRole("option")).toHaveLength(3);
  const [, middle] = within(where).getAllByRole("option");
  await userEvent.selectOptions(where, middle ?? "");
  expect(screen.getByRole("list").children).toHaveLength(2);
  expect(await axeViolations(document.body)).toEqual([]);
  await userEvent.click(screen.getByRole("button", { name: "Go back to there" }));
  expect(act).toHaveBeenLastCalledWith({ "undo-to": { to: 4, confirmed: false } });
  refuse("needs-confirmation");
  await userEvent.click(screen.getByRole("button", { name: "Go back anyway" }));
  expect(act).toHaveBeenLastCalledWith({ "undo-to": { to: 4, confirmed: true } });
});

it("lists what was said and no longer stands until they've dealt with it", async () => {
  const back = {
    at: 9,
    again: 2,
    said: [
      { text: say("edited-fact"), by: 9 },
      { seat: 1, text: say("chain-stopped"), by: 9 },
    ],
  };
  const { act } = show({ back });
  const part = within(screen.getByRole("region", { name: "After going back" }));
  expect(part.getByText("Told to Bo:")).toBeVisible();
  expect(part.getByText("Told to everyone:")).toBeVisible();
  expect(await axeViolations(document.body)).toEqual([]);
  await userEvent.click(part.getByRole("button", { name: "I've put that right" }));
  expect(part.queryByText("Told to Bo:")).toBeNull();
  await userEvent.click(part.getByRole("button", { name: "Put back the 2 steps after it" }));
  expect(act).toHaveBeenLastCalledWith("play-again");
});

it("offers someone who can't go back only what to put right", () => {
  const back = { at: 9, again: 2, said: [{ text: say("edited-fact"), by: 9 }] };
  show({ back, canUndo: false });
  expect(screen.getAllByRole("button")).toHaveLength(1);
  expect(screen.queryByText("Go back further")).toBeNull();
});

it("says who was told something in each step", async () => {
  show();
  await userEvent.click(screen.getByText("Go back further"));
  const where = screen.getByLabelText("Go back to just before");
  expect(within(where).getByRole("option", { name: /^Told to Bo: .*$/ })).toBeInTheDocument();
});
