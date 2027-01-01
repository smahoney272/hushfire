import { axeViolations } from "@hushfire/ui/testing";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { I18nextProvider } from "react-i18next";
import { describe, expect, it, vi } from "vitest";
import { createI18n } from "../../i18n";
import type { SideAsk, SideRoom, SideRooms as Side } from "../generated/protocol";
import { SideRooms } from "./SideRooms";

const names = ["Ana", "Ben", "Cai", "Dee"];
const seatName = (seat: number) => names[seat] ?? "";
const sideOf = (others: number[], ...rooms: Partial<SideRoom>[]): Side => ({
  others,
  rooms: rooms.map((room, n) => ({ number: n + 1, seats: [1], door: "knock", ...room })),
});

/** Ana's side rooms, or the Narrator's, and a way for the server to change them. */
function show(first: Side, narrator = false) {
  const go = vi.fn<(ask: SideAsk) => void>();
  let change: (side: Side) => void = () => undefined;
  function Rooms() {
    const [side, setSide] = useState(first);
    change = setSide;
    return (
      <SideRooms side={side} narrator={narrator} seatName={seatName} offline={false} go={go} />
    );
  }
  const { container } = render(
    <I18nextProvider i18n={createI18n("Lantern Club", "en")}>
      <main>
        <h1>The game</h1>
        <h2>Chat</h2>
        <Rooms />
      </main>
    </I18nextProvider>,
  );
  return { go, container, hear: (side: Side) => act(() => change(side)) };
}
const press = (name: string) => userEvent.click(screen.getByRole("button", { name }));

describe("side rooms", () => {
  it("are started by choosing who to ask", async () => {
    const { go, container } = show(sideOf([1, 2, 3]));
    expect(screen.getByText("Nobody is in a side room.")).toBeVisible();
    await userEvent.click(screen.getByText("Talk privately"));
    expect(screen.getByRole("button", { name: "Ask them in" })).toBeDisabled();
    const asked = within(screen.getByRole("group", { name: "Talk privately" }));
    await userEvent.click(asked.getByLabelText("Ben"));
    await userEvent.click(asked.getByLabelText("Dee"));
    expect(await axeViolations(container)).toEqual([]);
    await press("Ask them in");
    expect(go).toHaveBeenCalledExactlyOnceWith({ start: { with: [1, 3] } });
  });

  it("show whoever is asked in who's there, and let them say no", async () => {
    const { go } = show(sideOf([1, 2], { seats: [1, 2], you: "asked" }));
    expect(screen.getByText("Ben and Cai.", { exact: false })).toBeVisible();
    expect(screen.getByText("They've asked you in.")).toBeVisible();
    await press("Go into side room 1");
    expect(go).toHaveBeenLastCalledWith({ enter: { room: 1 } });
    // The button may go with what it did, and focus stays near.
    expect(screen.getByRole("heading", { name: "Side rooms" })).toHaveFocus();
    await press("No thanks");
    expect(go).toHaveBeenLastCalledWith({ decline: { room: 1 } });
  });

  it("can be knocked at until someone says not now", async () => {
    const { go, hear } = show(sideOf([1, 2]));
    hear(sideOf([1, 2], {}));
    await press("Knock at side room 1");
    expect(go).toHaveBeenLastCalledWith({ enter: { room: 1 } });
    hear(sideOf([1, 2], { you: "knocked" }));
    expect(screen.queryByRole("button", { name: "Knock at side room 1" })).toBeNull();
    await press("Stop knocking");
    expect(go).toHaveBeenLastCalledWith({ decline: { room: 1 } });
    hear(sideOf([1, 2], { you: "waiting" }));
    const news = screen.getByRole("log", { name: "Side room news" });
    expect(news).toHaveTextContent("Side room 1: just a moment.");
    hear(sideOf([1, 2], { you: "turned-away" }));
    expect(news).toHaveTextContent("Side room 1: not now.");
    expect(screen.getByText("They said: not now.")).toBeVisible();
    expect(screen.queryByRole("button", { name: /side room 1/ })).toBeNull();
    // A closed door has nothing to press, and an open one is walked through.
    hear(sideOf([1, 2], { door: "closed" }));
    expect(screen.queryByRole("button", { name: /side room 1/ })).toBeNull();
    hear(sideOf([1, 2], { door: "open" }));
    expect(screen.getByRole("button", { name: "Go into side room 1" })).toBeVisible();
  });

  it("let those inside answer a knock, choose the door, ask others and leave", async () => {
    const own: Partial<SideRoom> = { seats: [0, 1], you: "inside" };
    const { go, container, hear } = show(sideOf([1, 2, 3], own));
    hear(sideOf([1, 2, 3], { ...own, asked: [3], knocks: [{ seat: 2, waiting: false }] }));
    expect(screen.getByRole("log")).toHaveTextContent("Cai is knocking.");
    expect(screen.getByText("Asked in: Dee.")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    const knock = within(screen.getByRole("group", { name: "Cai is knocking." }));
    await userEvent.click(knock.getByRole("button", { name: "Just a moment" }));
    expect(go).toHaveBeenLastCalledWith({ answer: { seat: 2, answer: "wait" } });
    await userEvent.click(knock.getByRole("button", { name: "Not now" }));
    expect(go).toHaveBeenLastCalledWith({ answer: { seat: 2, answer: "turn-away" } });
    await press("Let Cai in");
    expect(go).toHaveBeenLastCalledWith({ answer: { seat: 2, answer: "let-in" } });
    expect(screen.getByRole("button", { name: "Knock first" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    await press("Closed");
    expect(go).toHaveBeenLastCalledWith({ "set-door": { door: "closed" } });
    await userEvent.click(screen.getByText("Ask someone else in"));
    // Dee has been asked already.
    const more = within(screen.getByRole("group", { name: "Ask someone else in" }));
    expect(more.getAllByRole("checkbox")).toHaveLength(1);
    await press("Back to the table");
    expect(go).toHaveBeenLastCalledWith("leave");
  });

  it("are the Narrator's to close, and not to go into", async () => {
    const rooms = sideOf([], { seats: [0, 1] }, { seats: [2, 3] });
    const { go, container, hear } = show(rooms, true);
    expect(screen.queryByText("Talk privately")).toBeNull();
    expect(screen.queryByRole("button", { name: /^Knock/ })).toBeNull();
    await press("Close side room 2");
    expect(go).toHaveBeenLastCalledWith({ close: { room: 2 } });
    await press("Call everyone back to the table");
    expect(go).toHaveBeenLastCalledWith("call-back");
    hear({ ...rooms, closing: true });
    await press("Send them back now");
    expect(go).toHaveBeenLastCalledWith({ close: {} });
    expect(await axeViolations(container)).toEqual([]);
  });

  it("warn everyone before they close, when nobody can start one", () => {
    const { hear } = show(sideOf([1, 2]));
    hear({ ...sideOf([1, 2], { seats: [0, 1], you: "inside" }), closing: true });
    const warning = /^Everyone is being called back to the table/;
    expect(screen.getByRole("log")).toHaveTextContent(warning);
    expect(screen.getByText(warning, { selector: "strong" })).toBeVisible();
    expect(screen.queryByText("Talk privately with someone else")).toBeNull();
  });

  it("say who has talked with whom, the latest first", async () => {
    const talked = [
      { day: 1, seats: [0, 1], seconds: 170 },
      { day: 2, seats: [1, 2, 3], seconds: 20 },
      { seats: [0, 3], seconds: 60 },
    ];
    const { container } = show({ ...sideOf([1, 2, 3]), talked });
    await userEvent.click(screen.getByText("Who has talked with whom"));
    const said = screen.getAllByRole("listitem").map((item) => item.textContent);
    expect(said).toEqual([
      "Ana and Dee, 1 minute",
      "Day 2: Ben, Cai, and Dee, less than a minute",
      "Day 1: Ana and Ben, 3 minutes",
    ]);
    expect(await axeViolations(container)).toEqual([]);
  });

  it("let someone turn a player down for the game, and change their mind", async () => {
    const { go, container, hear } = show(sideOf([1, 2]));
    await userEvent.click(screen.getByText("Turn someone down for this game"));
    const down = within(screen.getByRole("group", { name: "Turn someone down for this game" }));
    await userEvent.click(down.getByLabelText("Cai"));
    expect(go).toHaveBeenLastCalledWith({ refuse: { seat: 2, on: true } });
    hear({ ...sideOf([1, 2]), refusing: [2] });
    expect(down.getByLabelText("Cai")).toBeChecked();
    await userEvent.click(down.getByLabelText("Cai"));
    expect(go).toHaveBeenLastCalledWith({ refuse: { seat: 2, on: false } });
    expect(await axeViolations(container)).toEqual([]);
  });

  it("say what limits them, and stop offering talks once they're used up", async () => {
    const limits = { a_day: 2, seconds: 300, not_while_voting: true };
    const { container, hear } = show({ ...sideOf([1, 2], {}), limits, left: 1 });
    expect(screen.getByText("You can go into 1 more talk today.")).toBeVisible();
    expect(screen.getByText("Each player can go into 2 side room talks a day.")).toBeVisible();
    expect(screen.getByText("A talk in a side room lasts 5 minutes at most.")).toBeVisible();
    expect(screen.getByText("Nobody talks in private while a vote is open.")).toBeVisible();
    expect(screen.queryByText(/can read what players say/)).toBeNull();
    expect(screen.getByText("Talk privately")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    hear({ ...sideOf([1, 2], {}), limits, left: 0 });
    expect(screen.getByText("You can go into 0 more talks today.")).toBeVisible();
    expect(screen.queryByText("Talk privately")).toBeNull();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("tell everyone when the Narrator reads them", () => {
    const side = { ...sideOf([1]), limits: { narrator_reads: true } };
    const { container } = show(side);
    const read = "The Narrator can read what players say to each other in side rooms and whispers.";
    expect(screen.getByText(read)).toBeVisible();
    expect(screen.getByText(/only those inside and the Narrator can read/)).toBeVisible();
    container.remove();
    show(side, true);
    expect(screen.getByText(/You can read what they say/)).toBeVisible();
  });

  it("warn those inside when their talk is nearly out of time", () => {
    const inside = { seats: [0, 1], you: "inside" as const };
    const { hear } = show(sideOf([1, 2], inside));
    const news = screen.getByRole("log", { name: "Side room news" });
    expect(screen.queryByText("This talk is nearly out of time.")).toBeNull();
    hear(sideOf([1, 2], { ...inside, ending: true }));
    expect(within(news).getByText("This talk is nearly out of time.")).toBeInTheDocument();
    expect(screen.getAllByText("This talk is nearly out of time.")).toHaveLength(2);
    // Said once, however often the rooms are told.
    hear(sideOf([1, 2, 3], { ...inside, ending: true }));
    expect(within(news).getAllByText("This talk is nearly out of time.")).toHaveLength(1);
  });
});

it("goes back to the table with Alt and Q, while typing too, and only from a side room", async () => {
  const { go, hear } = show(sideOf([1, 2], { seats: [0, 1], you: "inside" }));
  const back = screen.getByRole("button", { name: "Back to the table" });
  expect(back).toHaveAttribute("aria-keyshortcuts", "Alt+Q");
  expect(back).toHaveAccessibleDescription(/press Alt and Q/);
  await userEvent.keyboard("q{Control>}{Alt>}q{/Alt}{/Control}");
  expect(go).not.toHaveBeenCalled();
  await userEvent.keyboard("{Alt>}q{/Alt}");
  expect(go).toHaveBeenCalledExactlyOnceWith("leave");
  hear(sideOf([1, 2]));
  await userEvent.keyboard("{Alt>}q{/Alt}");
  expect(go).toHaveBeenCalledTimes(1);
});

it("lets the Narrator send one player back and ask another in", async () => {
  const { go, container } = show({ ...sideOf([], { seats: [0, 1] }), free: [0, 1, 2, 3] }, true);
  await press("Send Ben back");
  expect(go).toHaveBeenLastCalledWith({ "send-back": { seat: 1 } });
  const whom = screen.getByLabelText("Ask someone into side room 1");
  expect(within(whom).queryByText("Ana")).toBeNull();
  await userEvent.selectOptions(whom, "Dee");
  await press("Ask Dee in");
  expect(go).toHaveBeenLastCalledWith({ "ask-into": { room: 1, seat: 3 } });
  expect(await axeViolations(container)).toEqual([]);
});
