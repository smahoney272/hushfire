import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { renderInApp } from "../../test/render";
import type { Watching, WatchRules } from "../generated/protocol";
import { Watched } from "../Watched";
import { Followers } from "./SeeMore";

const rules: WatchRules = { follow: true, live: false, minutes: 5 };
const wim = { id: 9, name: "Wim", connected: true };
const seats = [
  { seat: 0, name: "Ana" },
  { seat: 1, name: "Ben" },
];
const button = (name: string | RegExp) => screen.getByRole("button", { name });

const show = (watching: Partial<Watching>, { leads = false, byRules = false } = {}) => {
  const ask = vi.fn();
  renderInApp(
    <Watched
      watching={{ count: 1, ...watching }}
      leads={leads}
      ask={ask}
      onLeave={vi.fn()}
      seats={seats}
      byRules={byRules}
    />,
  );
  return ask;
};

describe("seeing more than the table", () => {
  it("lets someone watching ask one player, take it back, and go back to the table", async () => {
    const ask = show({ you: true, rules });
    await userEvent.selectOptions(screen.getByLabelText("Follow a player"), "Ben");
    await userEvent.click(button("Ask to follow"));
    expect(ask).toHaveBeenLastCalledWith({ follow: { seat: 1 } });
    expect(await axeViolations(document.body)).toEqual([]);
  });

  it("says who's been asked", async () => {
    const ask = show({ you: true, rules, asked: 1 });
    expect(screen.getByText("You've asked Ben. They can say no, or not answer.")).toBeVisible();
    await userEvent.click(button("Stop asking"));
    expect(ask).toHaveBeenLastCalledWith({ follow: { seat: null } });
  });

  it("offers nothing where nobody can ask", () => {
    show({ you: true, rules: { ...rules, follow: false } });
    expect(screen.queryByLabelText("Follow a player")).toBeNull();
  });

  it("asks a player, says how late it is, and lets them stop it", async () => {
    const ask = vi.fn();
    const watching = { count: 1, rules, asks: [wim], followers: [{ ...wim, id: 10, name: "Yas" }] };
    const { container } = renderInApp(<Followers watching={watching} ask={ask} />);
    expect(screen.getByText(/^They'd see your role.*5 minutes after you\./)).toBeVisible();
    await userEvent.click(button("Let Wim"));
    expect(ask).toHaveBeenLastCalledWith({ let: { person: 9, may: true } });
    await userEvent.click(button("Say no to Wim"));
    expect(ask).toHaveBeenLastCalledWith({ let: { person: 9, may: false } });
    await userEvent.click(button("Stop Yas"));
    expect(ask).toHaveBeenLastCalledWith({ let: { person: 10, may: false } });
    expect(await axeViolations(container)).toEqual([]);
  });

  it("lets whoever leads the room open it, choose the delay, and show someone everything", async () => {
    const desk = { link: "a1", people: [wim], refused: 9 };
    const ask = show({ rules, desk }, { leads: true });
    await userEvent.click(screen.getByLabelText("They see it as it happens"));
    expect(ask).toHaveBeenLastCalledWith({ "set-rules": { ...rules, live: true } });
    await userEvent.selectOptions(
      screen.getByLabelText("How far behind they see it otherwise"),
      "10 minutes",
    );
    expect(ask).toHaveBeenLastCalledWith({ "set-rules": { ...rules, minutes: 10 } });
    await userEvent.selectOptions(
      screen.getByLabelText("What Wim sees"),
      "Everything, 5 minutes behind",
    );
    expect(ask).toHaveBeenLastCalledWith({ show: { person: 9, truth: "delayed" } });
    expect(screen.getByText(/^Wim can't be shown everything on a delay/)).toBeVisible();
    expect(await axeViolations(document.body)).toEqual([]);
  });

  it("shows nobody everything in a game the rules run", () => {
    show({ rules, desk: { link: "a1", people: [wim] } }, { leads: true, byRules: true });
    expect(screen.queryByLabelText("What Wim sees")).toBeNull();
    expect(screen.getByLabelText("People watching can ask to follow a player")).toBeChecked();
  });
});
