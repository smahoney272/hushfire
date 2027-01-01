import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { loadEngine } from "@hushfire/engine/board";
import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { expect, it } from "vitest";
import type { LoadEngine } from "../../shared/loadEngine";
import { renderInApp } from "../../test/render";
import { SetupBuilder } from "./SetupBuilder";
import { useSetupPicks } from "./useSetup";

const bytes = readFileSync(
  resolve(import.meta.dirname, "../../../../../packages/engine/pkg/board_bg.wasm"),
);
const load = () => loadEngine(bytes);

function Builder({ with: engine = load }: { with?: LoadEngine }) {
  const [game, setGame] = useState("werewolf");
  const [pick, setPick] = useSetupPicks(game);
  return (
    <>
      <SetupBuilder game={game} pick={pick} onChange={setPick} load={engine} />
      <button onClick={() => setGame(game === "werewolf" ? "low-tide" : "werewolf")}>
        Another
      </button>
      <output>{JSON.stringify(pick)}</output>
    </>
  );
}

const picked = () =>
  JSON.parse(document.querySelector("output")?.textContent ?? "") as { playable: boolean };
const choose = (label: string, value: string) =>
  userEvent.selectOptions(screen.getByLabelText(label), value);
const open = async () => {
  await userEvent.click(screen.getByText("Change the setup"));
  await screen.findByRole("group", { name: "Roles that can be dealt" });
};

it("changes who can be dealt, how many, and for how many players", async () => {
  renderInApp(<Builder />);
  expect(screen.queryByRole("checkbox")).toBeNull();
  await open();
  expect(screen.getByText("This is the pack's own setup.")).toBeVisible();
  expect(await axeViolations(document.body)).toEqual([]);

  screen.getByRole("checkbox", { name: "Seer" }).focus();
  await userEvent.keyboard(" ");
  expect(screen.queryByLabelText("At most, for Seer")).toBeNull();
  await choose("At most, for Protector", "2");
  await choose("Most players", "8");
  await choose("With this many players", "7");
  await choose("The village", "6");
  expect(screen.getByText("With 7 players, the numbers add up to 8.")).toBeVisible();
  expect(picked().playable).toBe(false);
  await choose("The werewolves", "1");
  expect(screen.getByText("This can be played.")).toBeVisible();
  expect(picked()).toEqual({
    playable: true,
    changes: {
      players: { min: 5, max: 8 },
      without: ["seer"],
      copies: { protector: 2 },
      counts: { "7": { village: 6, werewolves: 1 } },
    },
  });
  expect(await axeViolations(document.body)).toEqual([]);

  await userEvent.click(screen.getByRole("button", { name: "Put it all back" }));
  expect(picked()).toEqual({ playable: true, changes: {} });
});

it("says once why a setup can't be played, however many tables that's for", async () => {
  renderInApp(<Builder />);
  await open();
  await userEvent.click(screen.getByRole("checkbox", { name: "Villager" }));
  expect(
    screen.getByText(/aren't enough roles to go round for 5, 6, .* and 15 players/),
  ).toBeVisible();
  await choose("Fewest players", "9");
  await choose("Most players", "6");
  expect(screen.getByText("The fewest players can't be more than the most.")).toBeVisible();
  expect(picked().playable).toBe(false);
  expect(await axeViolations(document.body)).toEqual([]);
});

it("keeps each game's changes while another is looked at", async () => {
  renderInApp(<Builder />);
  await open();
  await userEvent.click(screen.getByRole("checkbox", { name: "Seer" }));
  await userEvent.click(screen.getByRole("button", { name: "Another" }));
  await screen.findByText("This is the pack's own setup.");
  expect(screen.queryByRole("checkbox", { name: "Seer" })).toBeNull();
  await userEvent.click(screen.getByRole("button", { name: "Another" }));
  expect(await screen.findByRole("checkbox", { name: "Seer" })).not.toBeChecked();
});

it("says so when the engine can't be loaded, and leaves the setup alone", async () => {
  renderInApp(<Builder with={() => Promise.reject(new Error("no engine"))} />);
  await userEvent.click(screen.getByText("Change the setup"));
  expect(await screen.findByRole("alert")).toHaveTextContent(/can't be changed on this device/);
  expect(picked()).toEqual({ playable: true, changes: {} });
});
