import type { FactValue, Prompt } from "@hushfire/engine";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { describe, expect, it } from "vitest";
import { renderInApp } from "../test/render";
import { asks, liedTo, Narrators, type NarratorSeat } from "./Narrators";

const noViolations = async () => {
  const results = await axe.run(document.body, {
    rules: { "color-contrast": { enabled: false } },
  });
  expect(results.violations).toEqual([]);
};

const ask: Prompt = {
  id: "ask-narrator",
  label: "ask-narrator",
  kind: {
    "choose-options": {
      choices: [
        { id: "narrator-1", wording: { key: "narrator-1", details: {} } },
        { id: "narrator-2", wording: { key: "narrator-2", details: {} } },
      ],
      least: 1,
      most: 1,
    },
  },
  wording: { key: "ask-narrator", details: {} },
  required: false,
  canChange: true,
} as unknown as Prompt;

const swap: Prompt = {
  id: "swap-narrators",
  label: "swap-narrators",
  kind: "acknowledge",
  wording: { key: "swap-narrators", details: {} },
} as unknown as Prompt;

const seats: NarratorSeat[] = [
  { seat: 0, name: "Ana", asks: "narrator-2", liedTo: true, prompt: ask },
  { seat: 1, name: "Ben", asks: "narrator-1", liedTo: false, prompt: ask },
];

const named = (n: string) => (n === "narrator-1" ? "Narrator 1" : "Narrator 2");

describe("two Narrators on the board", () => {
  it("reads whom a seat asks and whether it's lied to from its true facts", () => {
    const facts: FactValue[] = [
      { fact: "asks", value: { name: "narrator-2" } },
      { fact: "lied-to", value: { "yes-no": true } },
    ];
    expect(asks(facts)).toBe("narrator-2");
    expect(liedTo(facts)).toBe(true);
    expect(asks([])).toBeUndefined();
    expect(liedTo([{ fact: "lied-to", value: { "yes-no": false } }])).toBe(false);
  });

  it("says in words whom each player asks and who lies to them, and switches a player", async () => {
    const user = userEvent.setup();
    const switched: string[] = [];
    renderInApp(
      <Narrators
        seats={seats}
        swap={swap}
        narratorName={named}
        onSwitch={(s, n) => switched.push(`${s.name} ${n}`)}
        onSwap={() => undefined}
      />,
    );
    expect(screen.getByText("Ana asks Narrator 2, who lies to them")).toBeTruthy();
    expect(screen.getByText("Ben asks Narrator 1, who tells them the truth")).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Ana asks Narrator 1 instead" }));
    expect(switched).toEqual(["Ana narrator-1"]);
    await noViolations();
  });

  it("swaps the two only once the Narrator confirms, by keyboard", async () => {
    const user = userEvent.setup();
    const swapped: string[] = [];
    const { unmount } = renderInApp(
      <Narrators
        seats={seats}
        swap={swap}
        narratorName={named}
        onSwitch={() => undefined}
        onSwap={(p) => swapped.push(p.id)}
      />,
    );
    const button = screen.getByRole("button", { name: "Swap the two Narrators" });
    button.focus();
    await user.keyboard("{Enter}");
    expect(screen.getByRole("group", { name: /^Swap the two Narrators\?/ })).toBeTruthy();
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Yes, swap them" }));
    expect(swapped).toEqual([]);
    await noViolations();
    await user.click(screen.getByRole("button", { name: "No, leave them" }));
    expect(document.activeElement).toBe(
      screen.getByRole("button", { name: "Swap the two Narrators" }),
    );
    await user.keyboard("{Enter}");
    await user.keyboard("{Enter}");
    expect(swapped).toEqual(["swap-narrators"]);
    // Once it's spent, the board says so and offers it no more.
    unmount();
    renderInApp(
      <Narrators
        seats={seats}
        narratorName={named}
        onSwitch={() => undefined}
        onSwap={() => undefined}
      />,
    );
    expect(screen.queryByRole("button", { name: "Swap the two Narrators" })).toBeNull();
    expect(
      screen.getByText("The two Narrators have swapped. That happens only once a game."),
    ).toBeTruthy();
    await noViolations();
  });
});
