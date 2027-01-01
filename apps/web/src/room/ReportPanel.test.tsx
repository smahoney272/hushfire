import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import type { Reported } from "./generated/protocol";
import type { Blocking } from "./BlockPerson";
import { ReportPanel } from "./ReportPanel";
import type { Captioned } from "./voice/captions";

const people = [
  { about: { person: 0 }, name: "The Narrator" },
  { about: { seat: 2 }, name: "Cai" },
];

const show = (about?: Reported, captions?: Captioned[]) => {
  const send = vi.fn(() => Promise.resolve({ kept: "r1" }));
  const onClose = vi.fn();
  const block = vi.fn<() => Promise<Blocking>>(() => Promise.resolve("blocked"));
  const { container } = renderInApp(
    <ReportPanel
      people={people}
      about={about}
      send={send}
      captions={captions}
      block={block}
      onClose={onClose}
      leave={null}
    />,
  );
  return { send, block, onClose, container };
};

const press = (name: string) => userEvent.click(screen.getByRole("button", { name }));

describe("reporting someone in the room", () => {
  it("starts with whoever's name they pressed, and needs only what's wrong", async () => {
    const { send, onClose, container } = show({ seat: 2 });
    expect(screen.getByRole("heading", { name: "Report someone" })).toHaveFocus();
    expect(screen.getByLabelText("Who is it about?")).toHaveDisplayValue("Cai");
    expect(screen.getByText(/part of the game/)).toBeVisible();
    await userEvent.selectOptions(screen.getByLabelText("What's wrong?"), "abuse");
    expect(await axeViolations(container)).toEqual([]);
    await press("Send the report");
    expect(send).toHaveBeenCalledExactlyOnceWith({ seat: 2 }, "abuse", "");
    expect(await screen.findByText(/Nobody in the room was told/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await press("Back to the room");
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("asks who it's about when they didn't start from a name, or that person has gone", async () => {
    const { send } = show({ seat: 9 });
    await userEvent.selectOptions(screen.getByLabelText("What's wrong?"), "cheating");
    await press("Send the report");
    expect(await screen.findByRole("alert")).toHaveTextContent("Choose someone who's in the room");
    expect(screen.getByLabelText("Who is it about?")).toBeInvalid();
    expect(send).not.toHaveBeenCalled();
    await userEvent.selectOptions(screen.getByLabelText("Who is it about?"), "The Narrator");
    await press("Send the report");
    expect(send).toHaveBeenCalledExactlyOnceWith({ person: 0 }, "cheating", "");
  });

  it("shows captions of that person only if the reporter chooses to", async () => {
    const said = { phrase: 1, came: 0, proof: { at: 1, mark: "m" } };
    const cais = { ...said, person: 3, seat: 2, name: "Cai", words: "Something awful" };
    const others = { ...said, person: 1, seat: 0, name: "Ana", words: "Something of theirs" };
    const { send, container } = show({ seat: 2 }, [others, cais]);
    const box = screen.getByRole("checkbox", { name: /captions I got of what Cai said/ });
    expect(box).not.toBeChecked();
    expect(screen.getByText("Something awful")).toBeInTheDocument();
    expect(screen.queryByText("Something of theirs")).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(box);
    await userEvent.selectOptions(screen.getByLabelText("What's wrong?"), "abuse");
    await press("Send the report");
    expect(send).toHaveBeenCalledExactlyOnceWith({ seat: 2 }, "abuse", "", [cais]);
  });

  it("blocks whoever they chose, saying first what that does", async () => {
    const { block, send, container } = show({ seat: 2 });
    expect(screen.getByText(/You both stay in this room/)).toBeVisible();
    block.mockResolvedValueOnce("no-account");
    await press("Block Cai");
    expect(await screen.findByRole("alert")).toHaveTextContent("Cai is here as a guest");
    await press("Block Cai");
    expect(block).toHaveBeenLastCalledWith({ seat: 2 });
    expect(await screen.findByText(/Cai is blocked, and wasn't told/)).toHaveFocus();
    expect(await axeViolations(container)).toEqual([]);
    // Someone else is another matter, and nobody was reported.
    await userEvent.selectOptions(screen.getByLabelText("Who is it about?"), "The Narrator");
    expect(screen.getByRole("button", { name: "Block The Narrator" })).toBeVisible();
    expect(send).not.toHaveBeenCalled();
  });

  it("offers no blocking until they've said whom", () => {
    show();
    expect(screen.queryByRole("button", { name: /^Block/ })).toBeNull();
  });
});
