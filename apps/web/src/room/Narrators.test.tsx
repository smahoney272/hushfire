import { axeViolations } from "@hushfire/ui/testing";
import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ComponentProps } from "react";
import { describe, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { Narrators } from "./Narrators";

const nia = { id: 0, name: "Nia", connected: true };
const bo = { id: 1, name: "Bo", connected: true };
const cai = { id: 2, name: "Cai", connected: true };

function show(props: Partial<ComponentProps<typeof Narrators>>) {
  const onHelp = vi.fn().mockResolvedValue("done");
  const onHandOver = vi.fn().mockResolvedValue("done");
  const onPlay = vi.fn().mockResolvedValue("done");
  renderInApp(
    <Narrators
      you={0}
      people={[nia, bo]}
      helpers={[]}
      others={[]}
      onHelp={onHelp}
      onHandOver={onHandOver}
      onPlay={onPlay}
      {...props}
    />,
  );
  return { onHelp, onHandOver, onPlay };
}

const button = (name: string) => screen.getByRole("button", { name });

describe("who runs the game", () => {
  it("says who's each of two Narrators, and lets the lead change it", async () => {
    const { onPlay } = show({ people: [nia, bo, cai], two: [0, 1] });
    const [first, second, third] = screen.getAllByRole("listitem");
    expect(first).toHaveTextContent("Narrator 1");
    expect(second).toHaveTextContent("Narrator 2");
    expect(third).not.toHaveTextContent(/· Narrator/);
    expect(await axeViolations(document.body)).toEqual([]);
    await userEvent.click(button("Make Cai Narrator 2"));
    expect(onPlay).toHaveBeenLastCalledWith(2, "narrator-2");
    expect(screen.queryByRole("button", { name: "Make Nia Narrator 1" })).toBeNull();
  });

  it("offers a helper no way to change who's which", () => {
    show({ you: 1, two: [0, 1] });
    expect(screen.queryByRole("button", { name: /^Make/ })).toBeNull();
  });

  it("lets the lead have someone help, and stop them", async () => {
    const { onHelp } = show({ helpers: [cai] });
    expect(screen.queryByRole("button", { name: "Have Cai help" })).toBeNull();
    await userEvent.selectOptions(
      screen.getByRole("combobox", { name: "Someone to help you" }),
      "Cai",
    );
    expect(await axeViolations(document.body)).toEqual([]);
    await userEvent.click(button("Have Cai help"));
    expect(onHelp).toHaveBeenLastCalledWith(2, true);
    await waitFor(() =>
      expect(screen.getByRole("heading", { name: "Who's running the game" })).toHaveFocus(),
    );
    await userEvent.click(button("Stop Bo helping"));
    expect(onHelp).toHaveBeenLastCalledWith(1, false);
  });

  it("lets the lead hand over to a co-Narrator or a player, and says why not", async () => {
    const onHandOver = vi.fn().mockResolvedValue("not-here");
    show({ others: [{ to: { seat: 3 }, name: "Dee" }], onHandOver });
    const to = screen.getByRole("combobox", { name: "Hand the game over to" });
    expect(to).toHaveAccessibleDescription(/A player gives up their seat/);
    await userEvent.selectOptions(to, "Bo");
    await userEvent.click(button("Hand over to Bo"));
    expect(onHandOver).toHaveBeenLastCalledWith({ person: 1 });
    expect(await screen.findByRole("alert")).toHaveTextContent("They aren't connected.");
    await userEvent.selectOptions(to, "Dee");
    await userEvent.click(button("Hand over to Dee"));
    expect(onHandOver).toHaveBeenLastCalledWith({ seat: 3 });
  });

  it("gives a co-Narrator only their own way out while the lead is there", async () => {
    const { onHelp } = show({ you: 1, helpers: [cai], decided: 0 });
    expect(screen.queryByRole("combobox")).toBeNull();
    expect(screen.queryByRole("button", { name: "Take over" })).toBeNull();
    expect(screen.getByText("The last thing was done by Nia.")).toBeVisible();
    await userEvent.click(button("Stop running the game"));
    expect(onHelp).toHaveBeenCalledExactlyOnceWith(1, false);
  });

  it("lets a co-Narrator take over from a lead who isn't connected", async () => {
    const { onHandOver } = show({ you: 1, people: [{ ...nia, connected: false }, bo] });
    expect(await axeViolations(document.body)).toEqual([]);
    await userEvent.click(button("Take over"));
    expect(onHandOver).toHaveBeenCalledExactlyOnceWith({ person: 1 });
  });
});
