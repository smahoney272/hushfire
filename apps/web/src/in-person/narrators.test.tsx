import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { loadEngine } from "@hushfire/engine/board";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { InPersonScreen } from "./InPersonScreen";

// This instance offers only Mistfall, which is played with two Narrators.
vi.mock("../instance", async (original) => {
  const { instance } = await original<typeof import("../instance")>();
  return {
    instance: { ...instance, content: { ...instance.content, enabled_games: ["mistfall"] } },
  };
});

const bytes = readFileSync(
  resolve(import.meta.dirname, "../../../../packages/engine/pkg/board_bg.wasm"),
);
const players = ["Ana", "Ben", "Cai", "Dee", "Eli"];
const press = (name: string | RegExp) => userEvent.click(screen.getByRole("button", { name }));

async function noViolations() {
  const results = await axe.run(document.body, { rules: { "color-contrast": { enabled: false } } });
  expect(results.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join()}`)).toEqual(
    [],
  );
}

beforeEach(() => localStorage.clear());

describe("two Narrators on the in-person board", () => {
  it("shows whom each player asks, switches a player as they say, and swaps the two once", async () => {
    renderInApp(<InPersonScreen load={() => loadEngine(bytes)} />);
    await userEvent.type(await screen.findByLabelText("Who's playing?"), players.join("\n"));
    await press("Start the game");
    await press("Deal at random");
    await press("Show everyone their role");
    await press("Everyone knows their role");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Night");

    await userEvent.click(screen.getByText("Two Narrators"));
    expect(screen.getByText("Ana asks Narrator 1, who tells them the truth")).toBeVisible();
    await noViolations();

    // Ana walks over to Narrator 2, the liar. The table sees whom she asks, and that the table
    // was told Narrator 2 lies.
    await press("Ana asks Narrator 2 instead");
    expect(screen.getByText("Ana asks Narrator 2, who lies to them")).toBeVisible();
    const table = within(screen.getByRole("region", { name: "Players" }));
    expect(table.getByRole("button", { name: /^Ana/ })).toHaveTextContent(
      "Asks Narrator 2, who lies",
    );

    // A secret swap: Narrator 2 now tells Ana the truth, though the table still believes otherwise.
    await press("Swap the two Narrators");
    await press("Yes, swap them");
    expect(screen.getByText("Ana asks Narrator 2, who tells them the truth")).toBeVisible();
    expect(screen.getByText("Ben asks Narrator 1, who lies to them")).toBeVisible();
    expect(table.getByRole("button", { name: /^Ana/ })).toHaveTextContent(
      "Asks Narrator 2, who lies",
    );
    expect(screen.queryByRole("button", { name: "Swap the two Narrators" })).toBeNull();
    expect(
      screen.getByText("The two Narrators have swapped. That happens only once a game."),
    ).toBeVisible();
    await noViolations();
  });
});
