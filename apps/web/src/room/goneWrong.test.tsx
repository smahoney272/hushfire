import type { Table } from "@hushfire/engine";
import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { OfferedSeats } from "./OfferedSeats";
import { CorrectedNote, PutRight } from "./PutRight";

const names = ["Ana", "Bo"];
const table: Table = {
  status: "playing",
  seats: [
    { seat: 0, alive: true, badges: [], revealed: [] },
    { seat: 1, alive: false, badges: [], revealed: [] },
  ],
  deadlines: [],
  roles: [],
};

it("offers the seats of those who've gone, and gives the one that's chosen", async () => {
  const onTake = vi.fn();
  const { container, unmount } = renderInApp(
    <OfferedSeats seats={[1]} names={names} onTake={onTake} />,
  );
  expect(within(screen.getByRole("main")).getByRole("status")).toHaveTextContent(
    "Someone has gone",
  );
  const take = screen.getByRole("button", { name: "Take Bo's seat" });
  expect(take).toHaveAccessibleDescription(/their role/);
  expect(await axeViolations(container)).toEqual([]);
  await userEvent.click(take);
  expect(onTake).toHaveBeenCalledExactlyOnceWith(1);
  unmount();
  renderInApp(<OfferedSeats seats={[]} names={names} onTake={onTake} />);
  expect(screen.queryByRole("button")).toBeNull();
});

it("lets a moderator put a game right once they've said why", async () => {
  const onPutRight = vi.fn();
  const begun = [{ phase: "setup" }, { phase: "night", number: 1 }];
  const { container } = renderInApp(
    <PutRight table={table} begun={begun} names={names} game="werewolf" onPutRight={onPutRight} />,
  );
  await userEvent.click(screen.getByText("Put this game right"));
  const what = screen.getByLabelText("What to do");
  const choices = within(what).getAllByRole("option");
  // The latest comes first, and each player can only be what they aren't.
  expect(choices).toHaveLength(5);
  expect(choices[1]).toHaveTextContent(/1/);
  expect(choices[3]).toHaveTextContent("Mark Ana as dead");
  expect(choices[4]).toHaveTextContent("Mark Bo as alive");
  expect(await axeViolations(container)).toEqual([]);
  const go = screen.getByRole("button", { name: "Put it right" });
  await userEvent.selectOptions(what, "Mark Bo as alive");
  await userEvent.click(go);
  expect(onPutRight).not.toHaveBeenCalled();
  await userEvent.type(screen.getByLabelText("Why (everyone reads this)"), "A mistaken tap.");
  await userEvent.click(go);
  expect(onPutRight).toHaveBeenCalledExactlyOnceWith(
    { "set-alive": { seat: 1, alive: true } },
    "A mistaken tap.",
  );
  await userEvent.selectOptions(what, choices[1] ?? "");
  await userEvent.type(screen.getByLabelText("Why (everyone reads this)"), "Again.{Enter}");
  expect(onPutRight).toHaveBeenLastCalledWith({ "back-to": begun[1] }, "Again.");
});

it("tells everyone what was put right and why", async () => {
  const corrected = { what: { "set-alive": { seat: 1, alive: false } }, why: "They'd left." };
  const { container } = renderInApp(<CorrectedNote corrected={corrected} names={names} />);
  expect(within(screen.getByRole("main")).getByRole("status")).toHaveTextContent(
    "A moderator put the game right: they marked Bo dead. Why: They'd left.",
  );
  expect(await axeViolations(container)).toEqual([]);
});
