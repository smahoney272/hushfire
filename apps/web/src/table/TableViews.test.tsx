import { accessibleName, axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { renderInApp } from "../test/render";
import type { TableModel, TableSeat } from "./model";
import { FilmsInSeats, SeatedPeople } from "./seated";
import { TableViews } from "./TableViews";

const seat = (n: number, state: TableSeat["state"] = "alive"): TableSeat => ({
  seat: n,
  name: `Player ${n + 1}`,
  state,
  status: state === "dead" ? "Dead" : "Alive",
});

const narrators: TableModel = { seats: [seat(0), seat(1, "dead"), seat(2), seat(3)] };

describe("the table views", () => {
  it("go round from the first seat for a viewer without one, in both views", async () => {
    renderInApp(<TableViews model={narrators} />);
    const circle = screen.getByRole("list", {
      name: "The circle, clockwise from the first seat",
    });
    expect(within(circle).getAllByRole("button")).toHaveLength(4);
    await userEvent.click(screen.getByRole("button", { name: "List" }));
    const list = screen.getByRole("list", { name: "Seats, clockwise from the first seat" });
    expect(within(list).getByRole("button", { name: accessibleName("Player 2, Dead") }));
  });

  it("show the picture and pronouns someone came in with, in both views", async () => {
    const people = [
      { seat: 2, pronouns: "she/her", picture: "owl" },
      { seat: 3, picture: "owl", photo: "p1" },
    ];
    const { container } = renderInApp(
      <SeatedPeople.Provider value={people}>
        <TableViews model={narrators} />
      </SeatedPeople.Provider>,
    );
    for (const view of ["Circle", "List"]) {
      await userEvent.click(screen.getByRole("button", { name: view }));
      const theirs = screen.getByRole("button", { name: /^Player 3/ });
      expect(theirs).toHaveTextContent("she/her");
      expect(theirs.querySelector(".hf-picture")).toHaveAttribute("data-picture", "owl");
      const photo = screen.getByRole("button", { name: /^Player 4/ }).querySelector("img");
      expect(photo).toHaveAttribute("src", "/api/photos/p1");
      expect(photo).toHaveAttribute("alt", "");
      const other = screen.getByRole("button", { name: /^Player 1/ });
      expect(other.querySelector(".hf-picture")).toHaveAttribute("data-picture", "made");
      // Dead is told in words and by the frame, so the picture stays.
      const dead = screen.getByRole("button", { name: /^Player 2/ });
      expect(dead).toHaveTextContent("Dead");
      expect(await axeViolations(container)).toEqual([]);
    }
  });

  it("show someone's camera in their seat, and never where they're asleep", async () => {
    const seats = [seat(0), seat(1, "dead"), { ...seat(2), state: "asleep" as const }];
    const film = <video data-testid="film" aria-hidden="true" />;
    const films = new Map([
      [0, film],
      [1, film],
      [2, film],
    ]);
    const { container } = renderInApp(
      <FilmsInSeats.Provider value={films}>
        <TableViews model={{ seats }} />
      </FilmsInSeats.Provider>,
    );
    const theirs = (n: number) => screen.getByRole("button", { name: new RegExp(`^Player ${n}`) });
    for (const n of [1, 2]) {
      expect(within(theirs(n)).getByTestId("film")).toBeVisible();
      expect(theirs(n).querySelector(".hf-picture")).toBeNull();
    }
    expect(within(theirs(3)).queryByTestId("film")).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("show only the players around a seat, the viewer's own first and then anyone's", async () => {
    const seats = [seat(0), seat(1, "dead"), seat(2), seat(3), seat(4, "dead")];
    renderInApp(<TableViews model={{ seats, you: 0 }} />);
    await userEvent.click(screen.getByRole("button", { name: "Nearby" }));
    const strip = () =>
      within(screen.getByRole("list", { name: "Players nearby, clockwise" }))
        .getAllByRole("listitem")
        .map((item) => item.textContent.replace(/, .*/, ""));
    expect(strip()).toEqual([
      "Nearest living beforePPlayer 4",
      "Just beforePPlayer 5",
      "HerePPlayer 1",
      "Just afterPPlayer 2",
      "Nearest living afterPPlayer 3",
    ]);
    expect(screen.getByLabelText("Around")).toHaveDisplayValue("Player 1 (you)");
    await userEvent.selectOptions(screen.getByLabelText("Around"), "Player 3");
    expect(strip()).toEqual([
      "Nearest living beforePPlayer 1",
      "Just beforePPlayer 2",
      "HerePPlayer 3",
      "Just afterPPlayer 4",
    ]);
    expect(await axeViolations(document.body)).toEqual([]);
  });

  it("keep pinned players at the top in every view, by keyboard", async () => {
    renderInApp(<TableViews model={narrators} />);
    await userEvent.click(screen.getByRole("button", { name: /^Player 3/ }));
    const pin = screen.getByRole("button", { name: "Pin Player 3 to the top" });
    expect(pin).toHaveAttribute("aria-pressed", "false");
    pin.focus();
    await userEvent.keyboard("{Enter}");
    expect(pin).toHaveAttribute("aria-pressed", "true");
    for (const view of ["List", "Nearby", "Circle"]) {
      await userEvent.click(screen.getByRole("button", { name: view }));
      const top = screen.getByRole("list", { name: "Pinned" });
      expect(within(top).getAllByRole("button")).toHaveLength(1);
      expect(within(top).getByRole("button", { name: /^Player 3/ })).toBeVisible();
      expect(await axeViolations(document.body)).toEqual([]);
    }
    await userEvent.click(pin);
    expect(screen.queryByRole("list", { name: "Pinned" })).toBeNull();
  });

  it("start on the list at a table too big for the circle", () => {
    const big: TableModel = { seats: Array.from({ length: 16 }, (_, n) => seat(n)) };
    renderInApp(<TableViews model={big} />);
    expect(screen.getByRole("button", { name: "List" })).toHaveAttribute("aria-pressed", "true");
  });

  it("start where the screen asks", () => {
    renderInApp(<TableViews model={narrators} initial="list" />);
    expect(screen.getByRole("list", { name: "Seats, clockwise from the first seat" }));
  });

  it("show more about the selected seat, and put it away when it's chosen again", async () => {
    renderInApp(
      <TableViews model={narrators} level={3} detail={(s) => <p>Notes on {s.name}</p>} />,
    );
    expect(screen.queryByText(/Notes on/)).toBeNull();
    const third = screen.getByRole("button", { name: /^Player 3/ });
    await userEvent.click(third);
    expect(third).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByText("Notes on Player 3")).toBeInTheDocument();
    const around = screen.getByRole("region", { name: "Around Player 3" });
    expect(within(around).getByRole("heading", { level: 3 })).toBeInTheDocument();
    expect(within(around).getByText("Skipped: Player 2 (Dead)")).toBeInTheDocument();
    expect(await axeViolations(document.body)).toEqual([]);
    await userEvent.click(third);
    expect(third).toHaveAttribute("aria-pressed", "false");
    expect(screen.queryByText(/Notes on/)).toBeNull();
  });
});
