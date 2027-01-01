import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Seat, type SeatState } from "./Seat";
import { accessibleName, axeViolations } from "./testing";

const states: [SeatState, string, string | null][] = [
  ["alive", "Alive", null],
  ["voted", "Spark given", "diamond"],
  ["on-the-block", "On the block", "triangle"],
  ["dead", "Dead", "cross"],
];

describe("Seat", () => {
  it("is one button named by its visible words, like 'Theo, On the block'", () => {
    render(<Seat name="Theo" state="on-the-block" status="On the block" />);
    expect(
      screen.getByRole("button", { name: accessibleName("Theo, On the block") }),
    ).toBeInTheDocument();
  });

  it.each(states)("shows %s with words and a shape, not colour alone", (state, words, glyph) => {
    const { container } = render(<Seat name="Kofi" state={state} status={words} />);
    expect(screen.getByText(words)).toBeInTheDocument();
    const shape = container.querySelector("[data-glyph]");
    if (glyph) expect(shape).toHaveAttribute("data-glyph", glyph);
    else expect(shape).toBeNull();
  });

  it("shows a night silhouette in place of the initial", () => {
    const { container } = render(<Seat name="Mara" state="asleep" status="Asleep" />);
    expect(container.querySelector(".hf-seat__silhouette")).not.toBeNull();
    expect(
      screen.getByRole("button", { name: accessibleName("Mara, Asleep") }),
    ).toBeInTheDocument();
  });

  it("names the viewer's own seat and pronouns", () => {
    render(<Seat name="Sam" pronouns="they/them" state="alive" status="Alive" youLabel="You" />);
    expect(
      screen.getByRole("button", { name: accessibleName("Sam they/them, You, Alive") }),
    ).toBeInTheDocument();
  });

  it("shows the viewer their own status in words beside 'You'", () => {
    render(<Seat name="Sam" state="on-the-block" status="On the block" youLabel="You" />);
    expect(screen.getByText("You")).toBeVisible();
    expect(screen.getByText("On the block")).toBeVisible();
    expect(
      screen.getByRole("button", { name: accessibleName("Sam, You, On the block") }),
    ).toBeInTheDocument();
  });

  it("carries a known faction as a glyph and a word", () => {
    const { container } = render(
      <Seat
        name="Theo"
        state="alive"
        status="Alive"
        layout="row"
        faction={{ kind: "shadow", label: "shadow", suspected: true }}
      />,
    );
    expect(
      screen.getByRole("button", { name: accessibleName("Theo, Alive, ? shadow") }),
    ).toBeInTheDocument();
    expect(container.querySelector('[data-glyph="crescent"]')).not.toBeNull();
  });

  it("selects with the keyboard and reports it", async () => {
    const onSelect = vi.fn();
    render(<Seat name="Ana" state="alive" status="Alive" onSelect={onSelect} selected />);
    const seat = screen.getByRole("button", { name: accessibleName("Ana, Alive") });
    expect(seat).toHaveAttribute("aria-pressed", "true");
    seat.focus();
    await userEvent.keyboard("{Enter}");
    await userEvent.keyboard(" ");
    expect(onSelect).toHaveBeenCalledTimes(2);
  });

  it("has no axe violations in any state", async () => {
    const { container } = render(
      <ul>
        {states.map(([state, words]) => (
          <li key={state}>
            <Seat name={state} state={state} status={words} />
          </li>
        ))}
      </ul>,
    );
    expect(await axeViolations(container)).toEqual([]);
  });

  it("isn't a button where there's nothing to press", () => {
    render(<Seat name="Theo" state="dead" status="Dead" still />);
    expect(screen.queryByRole("button")).toBeNull();
    expect(screen.getByText("Theo")).toBeInTheDocument();
    expect(screen.getByText("Dead")).toBeInTheDocument();
  });
});
