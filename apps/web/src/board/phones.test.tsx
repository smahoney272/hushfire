import type { FactValue, NarratorSeat, ToldTruth, View } from "@hushfire/engine";
import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { NarratorBoard } from "./NarratorBoard";

const alive: FactValue = { fact: "alive", value: { "yes-no": true } };
const learnt: ToldTruth = {
  told: { about: { seat: 2 }, fact: "team", value: { name: "werewolves" } },
  truth: { name: "werewolves" },
  correct: true,
  chosenBy: "test",
};

const view = (told: ToldTruth[]): View => ({
  table: {
    status: "playing",
    phase: "day",
    day: 1,
    seats: [0, 1, 2].map((seat) => ({ seat, alive: true, badges: [], revealed: [] })),
    roles: [],
    deadlines: [],
  },
  narrator: {
    waiting: [],
    warnings: [],
    prompts: [],
    seats: [0, 1, 2].map((seat): NarratorSeat => ({
      seat,
      facts: [alive],
      appears: [alive],
      told: seat < 2 ? told : [],
      you: { seat, told: [], prompts: [] },
    })),
  },
});

const board = (told: ToldTruth[], phones: number[], shown = told.map((_, i) => i)) => (
  <NarratorBoard
    players="here"
    phones={new Map(phones.map((seat) => [seat, shown]))}
    view={view(told)}
    lines={[]}
    names={["Ana", "Ben", "Cai"]}
    game="werewolf"
    timer={undefined}
    canUndo={false}
    refused={undefined}
    act={vi.fn()}
  >
    {null}
  </NarratorBoard>
);

/** The table as it changes, a step for each press of the button. */
function Steps({ steps }: { steps: [ToldTruth[], number[], number[]?][] }) {
  const [at, setAt] = useState(0);
  const [told, phones, shown] = steps[at] ?? [[], []];
  return (
    <>
      <button onClick={() => setAt(at + 1)}>Next step</button>
      {board(told, phones, shown)}
    </>
  );
}

const next = () => userEvent.click(screen.getByRole("button", { name: "Next step" }));

describe("a real table where only some players have a phone", () => {
  beforeEach(() => localStorage.clear());

  it("leaves the Narrator only the others to tell by hand", async () => {
    const more = { ...learnt, told: { ...learnt.told, about: { seat: 1 } } };
    renderInApp(
      <Steps
        steps={[
          [[], [0]],
          [[learnt], [0]],
          [[learnt], []],
          [[learnt, more], []],
        ]}
      />,
    );
    await next();
    const left = within(screen.getByRole("region", { name: "What to tell" }));
    expect(left.getByRole("button", { name: "Show Ben the card" })).toBeVisible();
    expect(left.queryByText("Ana")).toBeNull();
    expect(screen.getByRole("button", { name: /^Ana.*On their phone/ })).toBeVisible();
    expect(screen.queryByRole("button", { name: /^Ben.*On their phone/ })).toBeNull();
    expect(await axeViolations(document.body)).toEqual([]);

    // What their phone has shown them isn't due again when it drops.
    await next();
    expect(screen.queryByRole("button", { name: "Show Ana the card" })).toBeNull();
    // What comes while it's gone is.
    await next();
    expect(screen.getByRole("button", { name: "Show Ana the card" })).toBeVisible();
  });

  it("leaves the Narrator what phones aren't used for", async () => {
    renderInApp(
      <Steps
        steps={[
          [[], [0]],
          [[learnt], [0], []],
        ]}
      />,
    );
    await next();
    expect(screen.getByRole("button", { name: "Show Ana the card" })).toBeVisible();
  });
});
