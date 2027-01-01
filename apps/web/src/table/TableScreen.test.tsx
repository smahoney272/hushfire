import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { accessibleName } from "@hushfire/ui/testing";
import { describe, expect, it } from "vitest";
import { mockMedia, renderAt } from "../test/render";

describe("the table screen", () => {
  it("shows the circle by default, seats in order from you", async () => {
    await renderAt("/table/sample");
    const circle = await screen.findByRole("list", {
      name: accessibleName("The circle, clockwise from you"),
    });
    const seats = within(circle).getAllByRole("button");
    expect(seats).toHaveLength(12);
    expect(seats[0]).toHaveAccessibleName(accessibleName("Sam they/them, You, Alive"));
    expect(seats[3]).toHaveAccessibleName(accessibleName("Theo he/him, On the block, ? shadow"));
  });

  it("starts narrow phones on the list", async () => {
    mockMedia(["(max-width: 399px)"]);
    await renderAt("/table/sample");
    expect(
      await screen.findByRole("list", { name: accessibleName("Seats, clockwise from you") }),
    ).toBeVisible();
  });

  it("switches between circle and list with the same seats, and says so", async () => {
    await renderAt("/table/sample");
    const listButton = await screen.findByRole("button", { name: "List" });
    expect(listButton).toHaveAttribute("aria-pressed", "false");
    await userEvent.click(listButton);
    expect(listButton).toHaveAttribute("aria-pressed", "true");
    const list = screen.getByRole("list", { name: accessibleName("Seats, clockwise from you") });
    expect(within(list).getAllByRole("listitem")).toHaveLength(12);
    expect(
      screen.queryByRole("list", { name: accessibleName("The circle, clockwise from you") }),
    ).toBeNull();
    expect(screen.getByRole("status")).toHaveTextContent("Showing the List view.");
  });

  it("selects a seat by keyboard and shows who sits around it", async () => {
    await renderAt("/table/sample");
    const theo = await screen.findByRole("button", { name: /^Theo/ });
    theo.focus();
    await userEvent.keyboard("{Enter}");
    expect(theo).toHaveAttribute("aria-pressed", "true");
    const around = screen.getByRole("region", { name: "Around Theo" });
    expect(within(around).getByText("Ana")).toBeInTheDocument();
    expect(within(around).getByText("Mara")).toBeInTheDocument();
    expect(within(around).getByText("Skipped: Jules (Dead)")).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent(
      "Theo selected. Nearest living: Ana and Mara.",
    );
  });

  it("tells the timer in words as well as digits", async () => {
    await renderAt("/table/sample");
    expect(await screen.findByText("Time left today:", { exact: false })).toBeInTheDocument();
  });
});
