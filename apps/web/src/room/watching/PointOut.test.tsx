import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { renderInApp } from "../../test/render";
import { PointOut } from "./PointOut";

const seats = [
  { seat: 0, name: "Ana" },
  { seat: 1, name: "Ben" },
  { seat: 2, name: "Cai" },
];
const button = (name: string) => screen.getByRole("button", { name });

describe("pointing things out on a stream", () => {
  it("marks a player, and draws an arrow between two", async () => {
    const ask = vi.fn();
    const marks = { seats: [1], arrows: [{ from: 1, to: 2 }] };
    renderInApp(<PointOut marks={marks} seats={seats} ask={ask} />);
    await userEvent.click(screen.getByText("Point things out on your stream"));
    await userEvent.click(screen.getByLabelText("Ana"));
    expect(ask).toHaveBeenLastCalledWith({ mark: { ...marks, seats: [1, 0] } });
    await userEvent.click(screen.getByLabelText("Ben"));
    expect(ask).toHaveBeenLastCalledWith({ mark: { ...marks, seats: [] } });

    // An arrow has to go somewhere else.
    await userEvent.selectOptions(screen.getByLabelText("An arrow from"), "Ana");
    await userEvent.selectOptions(screen.getByLabelText("To"), "Ana");
    expect(button("Draw the arrow")).toHaveAttribute("aria-disabled", "true");
    await userEvent.click(button("Draw the arrow"));
    expect(ask).toHaveBeenCalledTimes(2);
    await userEvent.selectOptions(screen.getByLabelText("To"), "Cai");
    await userEvent.click(button("Draw the arrow"));
    expect(ask).toHaveBeenLastCalledWith({
      mark: { ...marks, arrows: [...marks.arrows, { from: 0, to: 2 }] },
    });
    await userEvent.click(button("Remove the arrow from Ben to Cai"));
    expect(ask).toHaveBeenLastCalledWith({ mark: { ...marks, arrows: [] } });
    await userEvent.click(button("Clear it all"));
    expect(ask).toHaveBeenLastCalledWith({ mark: { seats: [], arrows: [] } });
    expect(await axeViolations(document.body)).toEqual([]);
  });
});
