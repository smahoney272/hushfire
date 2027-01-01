import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { createWording } from "../game/wording";
import { renderInApp } from "../test/render";
import { Tracks } from "./Tracks";

const table = { status: "playing" as const, seats: [], roles: [], deadlines: [] };
const wording = createWording(() => "");

it("says where each track stands, and draws the same", async () => {
  const tracks = [
    { name: "missions-passed", at: 2, steps: [1, 3] },
    { name: "unrest", at: 4, steps: [] },
    { name: "long", at: 1, steps: [40] },
  ];
  const { container } = renderInApp(<Tracks table={{ ...table, tracks }} wording={wording} />);
  const [passed, unrest, long] = screen.getAllByRole("listitem");
  expect(passed).toHaveTextContent("missions passed: 2 of 3");
  expect(unrest).toHaveTextContent("unrest: 4");
  expect(long).toHaveTextContent("long: 1 of 40");
  // The marks are for eyes only, and a track too long to count has none.
  expect(container.querySelectorAll(".tracks__marks")).toHaveLength(1);
  expect(container.querySelector(".tracks__marks")).toHaveAttribute("aria-hidden", "true");
  expect(container.querySelectorAll("[data-reached]")).toHaveLength(2);
  expect(container.querySelectorAll("[data-step]")).toHaveLength(2);
  expect(await axeViolations(container)).toEqual([]);
});

it("draws nothing in a game with no tracks", () => {
  renderInApp(<Tracks table={table} wording={wording} />);
  expect(screen.queryByRole("list")).toBeNull();
});
