import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { Thank, type Thanking } from "./Thank";

const people = [
  { about: { person: 0 }, name: "Nia (Narrator)" },
  { about: { seat: 2 }, name: "Cai" },
];

const show = (offline = false) => {
  const send = vi.fn(() => Promise.resolve<Thanking>("thanked"));
  const { container } = renderInApp(<Thank people={people} offline={offline} send={send} />);
  return { send, container };
};

const go = () => userEvent.click(screen.getByRole("button", { name: "Send thanks" }));
const whom = () => screen.getByLabelText("Whom would you like to thank?");
const tick = (name: string) => userEvent.click(screen.getByRole("checkbox", { name }));

describe("thanking someone after a game", () => {
  it("asks whom and what for, and says they aren't told who", async () => {
    const { send, container } = show();
    expect(screen.getByText(/and not who/)).toBeVisible();
    await go();
    expect(screen.getByRole("alert")).toHaveTextContent("Choose whom to thank");
    expect(whom()).toBeInvalid();
    await userEvent.selectOptions(whom(), "Cai");
    await go();
    expect(screen.getByRole("alert")).toHaveTextContent("Choose at least one thing");
    expect(await axeViolations(container)).toEqual([]);
    expect(send).not.toHaveBeenCalled();
    await tick("Being a good sport");
    await go();
    expect(send).toHaveBeenCalledExactlyOnceWith({ seat: 2 }, ["good-sport"]);
    expect(await screen.findByText("Your thanks to Cai are sent.")).toHaveFocus();
    expect(whom()).toHaveDisplayValue("Choose someone");
    expect(screen.getByRole("checkbox", { name: "Being a good sport" })).not.toBeChecked();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("offers running the game well only for whoever ran it", async () => {
    const { send } = show();
    await userEvent.selectOptions(whom(), "Nia (Narrator)");
    await tick("Running the game well");
    await tick("Explaining things well");
    await userEvent.selectOptions(whom(), "Cai");
    expect(screen.queryByRole("checkbox", { name: "Running the game well" })).toBeNull();
    await go();
    expect(send).toHaveBeenCalledExactlyOnceWith({ seat: 2 }, ["good-teacher"]);
  });

  it("says why it couldn't, and keeps what they chose", async () => {
    const { send } = show();
    send.mockResolvedValueOnce("no-account");
    await userEvent.selectOptions(whom(), "Cai");
    await tick("Making people welcome");
    await go();
    expect(await screen.findByRole("alert")).toHaveTextContent("Cai is here as a guest");
    expect(whom()).toHaveDisplayValue("Cai");
    expect(screen.getByRole("checkbox", { name: "Making people welcome" })).toBeChecked();
  });
});
