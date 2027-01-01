import type { Answer, Prompt, View } from "@hushfire/engine";
import { moments } from "@hushfire/engine/samples";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { PromptControl, type PromptWords } from "./PromptControl";
import { axeViolations } from "./testing";

const names = ["Ana", "Ben", "Cai", "Dee", "Eli"];
const words: PromptWords = {
  yes: "Yes",
  no: "No",
  confirm: "Confirm",
  pick: (least, most) => `Pick ${least} to ${most}`,
  together: (seats, by) =>
    `With ${seats.map((s) => names[s]).join(", ")}${by === undefined ? "" : `, chosen by ${names[by]}`}`,
  characters: (count, most) => `${count} of ${most} characters`,
  unavailable: "These words are no longer kept.",
};

const base: Prompt = {
  id: "vote-1",
  label: "vote",
  wording: { key: "who", details: {} },
  kind: { "choose-seats": { choices: [0, 1, 2], least: 1, most: 1 } },
  canChange: true,
  standing: "asked",
};

const kept: Partial<Record<string, string>> = { "7": "By the well" };

function control(changes: Partial<Prompt>, onAnswer: (answer: Answer) => void = vi.fn()) {
  return (
    <PromptControl
      prompt={{ ...base, ...changes }}
      say={(text) => text.key}
      seatName={(seat) => names[seat] ?? "?"}
      words={words}
      onAnswer={onAnswer}
      written={(id) => kept[id]}
    />
  );
}

const write = (most = 20): Partial<Prompt> => ({ kind: { write: { most } }, label: "note" });

const button = (name: string) => screen.getByRole("button", { name });

describe("PromptControl", () => {
  it("sends a chosen seat only once it's confirmed", async () => {
    const onAnswer = vi.fn();
    render(control({}, onAnswer));
    expect(screen.getByRole("group", { name: "who" })).toBeInTheDocument();
    expect(button("Confirm")).toBeDisabled();
    await userEvent.click(button("Ana"));
    await userEvent.click(button("Cai"));
    expect(button("Ana")).toHaveAttribute("aria-pressed", "false");
    expect(onAnswer).not.toHaveBeenCalled();
    await userEvent.click(button("Confirm"));
    expect(onAnswer).toHaveBeenCalledExactlyOnceWith({ seats: [2] });
  });

  it("keeps to the fewest and the most", async () => {
    const onAnswer = vi.fn();
    const choices = ["a", "b", "c"].map((id) => ({ id, wording: { key: id, details: {} } }));
    render(control({ kind: { "choose-options": { choices, least: 2, most: 2 } } }, onAnswer));
    expect(screen.getByText("Pick 2 to 2")).toBeInTheDocument();
    await userEvent.click(button("a"));
    expect(button("Confirm")).toBeDisabled();
    await userEvent.click(button("b"));
    expect(button("c")).toBeDisabled();
    await userEvent.click(button("Confirm"));
    expect(onAnswer).toHaveBeenCalledExactlyOnceWith({ options: ["a", "b"] });
  });

  it("is worked by keyboard alone", async () => {
    const onAnswer = vi.fn();
    render(control({}, onAnswer));
    await userEvent.tab();
    await userEvent.keyboard(" ");
    button("Confirm").focus();
    await userEvent.keyboard("{Enter}");
    expect(onAnswer).toHaveBeenCalledWith({ seats: [0] });
  });

  it("sends yes, no, a pass and a single button at once", async () => {
    const onAnswer = vi.fn();
    const pass = { key: "nobody", details: {} };
    const { rerender } = render(control({ kind: "yes-no", pass }, onAnswer));
    await userEvent.click(button("Yes"));
    await userEvent.click(button("No"));
    await userEvent.click(button("nobody"));
    rerender(control({ kind: "acknowledge" }, onAnswer));
    await userEvent.click(button("who"));
    expect(onAnswer.mock.calls).toEqual([
      [{ "yes-no": true }],
      [{ "yes-no": false }],
      ["pass"],
      ["acknowledge"],
    ]);
  });

  it("shows hints beside the question, which stop nothing", async () => {
    const onAnswer = vi.fn();
    const hints = [{ key: "told before", details: {} }];
    const { container } = render(<main>{control({ hints }, onAnswer)}</main>);
    expect(within(screen.getByRole("group")).getByRole("listitem")).toHaveTextContent(
      "told before",
    );
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(button("Cai"));
    await userEvent.click(button("Confirm"));
    expect(onAnswer).toHaveBeenCalledExactlyOnceWith({ seats: [2] });
  });

  it("shows the answer as it stands, with a tick as well as colour", () => {
    const { container } = render(control({ current: { seats: [1] } }));
    expect(button("Ben")).toHaveAttribute("aria-pressed", "true");
    expect(container.querySelectorAll(".hf-choice__tick")).toHaveLength(1);
    expect(button("Confirm")).toBeDisabled();
    expect(button("Ana")).toBeEnabled();
  });

  it("fills in a suggested answer, which can be sent as it is or changed", async () => {
    const onAnswer = vi.fn();
    const kind: Prompt["kind"] = { "choose-seats": { choices: [0, 1, 2, 3], least: 2, most: 2 } };
    const { rerender } = render(control({ kind, suggested: { seats: [1, 3] } }, onAnswer));
    expect(button("Ben")).toHaveAttribute("aria-pressed", "true");
    expect(button("Dee")).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(button("Confirm"));
    expect(onAnswer).toHaveBeenLastCalledWith({ seats: [1, 3] });
    rerender(control({ kind, id: "again", suggested: { seats: [1, 3] } }, onAnswer));
    await userEvent.click(button("Dee"));
    await userEvent.click(button("Ana"));
    await userEvent.click(button("Confirm"));
    expect(onAnswer).toHaveBeenLastCalledWith({ seats: [0, 1] });
  });

  it("shows the answer as it stands rather than a suggested one", () => {
    render(control({ current: { seats: [2] }, suggested: { seats: [0] } }));
    expect(button("Cai")).toHaveAttribute("aria-pressed", "true");
    expect(button("Ana")).toHaveAttribute("aria-pressed", "false");
    expect(button("Confirm")).toBeDisabled();
  });

  it("draws a suggested answer without axe violations", async () => {
    const choices = ["a", "b"].map((id) => ({ id, wording: { key: id, details: {} } }));
    const { container } = render(
      <>
        {control({ suggested: { seats: [1] } })}
        {control({
          id: "b",
          kind: { "choose-options": { choices, least: 1, most: 1 } },
          suggested: { options: ["b"] },
        })}
      </>,
    );
    expect(await axeViolations(container)).toEqual([]);
  });

  it("can't be changed once answered, if the rules say so", () => {
    render(control({ current: { "yes-no": false }, kind: "yes-no", canChange: false }));
    for (const choice of screen.getAllByRole("button")) expect(choice).toBeDisabled();
  });

  it("follows a teammate's choice", async () => {
    const { rerender } = render(control({ together: { seats: [0, 3] } }));
    await userEvent.click(button("Ana"));
    rerender(control({ together: { seats: [0, 3], by: 3 }, current: { seats: [2] } }));
    expect(screen.getByText("With Ana, Dee, chosen by Dee")).toBeInTheDocument();
    expect(button("Cai")).toHaveAttribute("aria-pressed", "true");
    expect(button("Ana")).toHaveAttribute("aria-pressed", "false");
  });

  it("sends written words only once they're confirmed", async () => {
    const onAnswer = vi.fn();
    render(control(write(), onAnswer));
    const box = screen.getByRole("textbox", { name: "who" });
    expect(button("Confirm")).toBeDisabled();
    await userEvent.type(box, "   ");
    expect(button("Confirm")).toBeDisabled();
    await userEvent.type(box, "A note");
    expect(onAnswer).not.toHaveBeenCalled();
    await userEvent.click(button("Confirm"));
    expect(onAnswer).toHaveBeenCalledExactlyOnceWith({ text: "   A note" });
  });

  it("says how much is written, and stops at the most", async () => {
    render(control(write(5)));
    const box = screen.getByRole("textbox", { name: "who" });
    expect(box).toHaveAccessibleDescription("0 of 5 characters");
    await userEvent.type(box, "abcdefgh");
    expect(box).toHaveValue("abcde");
    expect(box).toHaveAccessibleDescription("5 of 5 characters");
  });

  it("is written and sent by keyboard alone", async () => {
    const onAnswer = vi.fn();
    render(control({ ...write(), pass: { key: "nothing", details: {} } }, onAnswer));
    await userEvent.tab();
    expect(screen.getByRole("textbox", { name: "who" })).toHaveFocus();
    await userEvent.keyboard("Hi");
    await userEvent.tab();
    expect(button("Confirm")).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    await userEvent.tab();
    await userEvent.keyboard(" ");
    expect(onAnswer.mock.calls).toEqual([[{ text: "Hi" }], ["pass"]]);
  });

  it("shows written words as they stand, and says when they're no longer kept", () => {
    const { rerender } = render(control({ ...write(), current: { written: "7" } }));
    expect(screen.getByRole("textbox", { name: "who" })).toHaveValue("By the well");
    expect(button("Confirm")).toBeDisabled();
    rerender(control({ ...write(), current: { written: "8" } }));
    const box = screen.getByRole("textbox", { name: "who" });
    expect(box).toHaveValue("");
    expect(box).toHaveAccessibleDescription("These words are no longer kept. 0 of 20 characters");
  });

  it("can't be rewritten once written, if the rules say so", () => {
    render(control({ ...write(), current: { written: "7" }, canChange: false }));
    expect(screen.getByRole("textbox", { name: "who" })).toHaveAttribute("readonly");
    expect(button("Confirm")).toBeDisabled();
  });

  it("draws a write prompt in each of its states without axe violations", async () => {
    const { container } = render(
      <>
        {control(write())}
        {control({ ...write(), id: "b", pass: { key: "nothing", details: {} } })}
        {control({ ...write(), id: "c", current: { written: "7" }, canChange: false })}
        {control({ ...write(), id: "d", current: { written: "8" } })}
      </>,
    );
    expect(await axeViolations(container)).toEqual([]);
  });

  it("draws every prompt of a whole sample game without axe violations", async () => {
    const all = ({ narrator }: View): Prompt[] =>
      narrator ? [...narrator.prompts, ...narrator.seats.flatMap((seat) => seat.you.prompts)] : [];
    const prompts = Object.values(moments).flatMap((moment) => all(moment.narrator));
    expect(prompts.length).toBeGreaterThan(10);
    const { container } = render(prompts.map((prompt, i) => <div key={i}>{control(prompt)}</div>));
    expect(await axeViolations(container)).toEqual([]);
  });
});
