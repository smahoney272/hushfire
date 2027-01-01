import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { WaitingList } from "./WaitingList";

const seats = [
  { seat: 0, name: "Ana", gone: false },
  { seat: 1, name: "Cai", gone: false },
  { seat: 5, name: "Gus", gone: false },
];
const fay = { id: 8, name: "Fay", connected: true };

describe("the Narrator's waiting list", () => {
  it("seats someone last, or wherever the Narrator chooses", async () => {
    const onSeat = vi.fn();
    renderInApp(<WaitingList waiting={[fay]} seats={seats} onSeat={onSeat} onReplace={vi.fn()} />);
    const list = screen.getByRole("region", { name: "Waiting for a seat" });
    const where = within(list).getByRole("combobox", { name: "Where Fay sits" });
    expect(
      within(where)
        .getAllByRole("option")
        .map((o) => o.textContent),
    ).toEqual(["First", "After Ana", "After Cai", "After Gus"]);
    await userEvent.click(within(list).getByRole("button", { name: "Seat Fay" }));
    expect(onSeat).toHaveBeenLastCalledWith(8, 5);
    await userEvent.selectOptions(where, "First");
    await userEvent.click(within(list).getByRole("button", { name: "Seat Fay" }));
    expect(onSeat).toHaveBeenLastCalledWith(8, null);
    expect(await axeViolations(document.body)).toEqual([]);
  });

  it("gives someone the seat of a player who's gone, unless they come back first", async () => {
    const [onSeat, onReplace] = [vi.fn(), vi.fn()];
    const Table = () => {
      const [gone, setGone] = useState(true);
      return (
        <>
          <WaitingList
            waiting={[fay]}
            seats={seats.map((s) => (s.seat === 1 ? { ...s, gone } : s))}
            onSeat={onSeat}
            onReplace={onReplace}
          />
          <button onClick={() => setGone(false)}>Cai comes back</button>
        </>
      );
    };
    renderInApp(<Table />);
    const where = screen.getByRole("combobox", { name: "Where Fay sits" });
    const group = within(where).getByRole("group", { name: /isn't connected/ });
    expect(within(group).getAllByRole("option")).toHaveLength(1);
    await userEvent.selectOptions(where, "In Cai's seat");
    expect(screen.getByText("Fay will see everything that seat has been told.")).toBeVisible();
    expect(await axeViolations(document.body)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Seat Fay" }));
    expect(onReplace).toHaveBeenCalledExactlyOnceWith(8, 1);
    await userEvent.click(screen.getByRole("button", { name: "Cai comes back" }));
    expect(where).toHaveDisplayValue("After Gus");
    expect(onSeat).not.toHaveBeenCalled();
  });

  it("isn't shown when nobody is waiting", () => {
    renderInApp(<WaitingList waiting={[]} seats={seats} onSeat={vi.fn()} onReplace={vi.fn()} />);
    expect(screen.queryByRole("region")).toBeNull();
  });
});
