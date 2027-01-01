import type { OfferedGame, Wish } from "@hushfire/engine/board";
import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { StartForm } from "./StartForm";
import { wishesFor } from "./WishChoice";

const games: OfferedGame[] = [{ id: "werewolf", least: 5, most: 15 }];
const names = ["Ana", "Ben", "Cai", "Dee", "Eli"];

describe("what players would rather be dealt", () => {
  it("is chosen by keyboard for each player, and goes with their seat", async () => {
    const onStart =
      vi.fn<
        (game: string, names: string[], mods: string[], wishes: Record<number, Wish>) => void
      >();
    renderInApp(<StartForm games={games} names={names} onStart={onStart} />);
    await userEvent.click(screen.getByText("Has anyone asked for something?"));
    const cai = within(screen.getByRole("group", { name: "Cai" }));
    cai.getByRole("checkbox", { name: "Something simple" }).focus();
    await userEvent.keyboard(" ");
    await userEvent.click(cai.getByRole("checkbox", { name: "Rather not: The werewolves" }));
    const dee = within(screen.getByRole("group", { name: "Dee" }));
    await userEvent.click(dee.getByRole("checkbox", { name: "Something simple" }));
    await userEvent.click(dee.getByRole("checkbox", { name: "Something simple" }));
    expect(await axeViolations(document.body)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Start the game" }));
    const wished = { 2: { simple: true, avoids: ["werewolves"] } };
    expect(onStart).toHaveBeenCalledExactlyOnceWith("werewolf", names, [], wished, {}, undefined);
  });

  it("leaves out what the game chosen doesn't have", () => {
    const wishes = {
      Ben: { simple: false, avoids: ["werewolves", "mafia"] },
      Zoe: { simple: true },
    };
    expect(wishesFor("mafia-small-town", names, wishes)).toEqual({
      1: { simple: false, avoids: ["mafia"] },
    });
    expect(wishesFor("low-tide", names, wishes)).toEqual({});
  });
});
