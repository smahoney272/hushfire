import { builtInGames, type GameModifier } from "@hushfire/engine/games";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { useState } from "react";
import { expect, it } from "vitest";
import { renderInApp } from "../test/render";
import { ModifierChoice } from "./ModifierChoice";
import { modifiersFor } from "./modifiers";
import { createWording } from "./wording";

function Choice({ modifiers }: { modifiers: readonly GameModifier[] }) {
  const [chosen, setChosen] = useState<string[]>([]);
  return (
    <>
      <ModifierChoice game="werewolf" modifiers={modifiers} chosen={chosen} onChange={setChosen} />
      <output>{chosen.join()}</output>
    </>
  );
}

it("offers each modifier with what it does, and turns them on and off", async () => {
  renderInApp(<Choice modifiers={modifiersFor("werewolf")} />);
  const secret = screen.getByRole("checkbox", { name: "Secret ballots" });
  expect(secret).toHaveAccessibleDescription(/never who cast them/);
  expect(secret).not.toBeChecked();
  await userEvent.click(secret);
  await userEvent.click(screen.getByRole("checkbox", { name: "Teams only" }));
  expect(screen.getByText("secret-ballots,teams-only")).toBeVisible();
  await userEvent.click(secret);
  expect(screen.getByText("teams-only")).toBeVisible();
  const results = await axe.run(document.body, { rules: { "color-contrast": { enabled: false } } });
  expect(results.violations).toEqual([]);
});

it("says why one can't go with another that's on, and leaves it off", async () => {
  const pair = [
    { id: "secret-ballots", excludes: ["teams-only"] },
    { id: "teams-only", excludes: ["secret-ballots"] },
  ];
  renderInApp(<Choice modifiers={pair} />);
  await userEvent.click(screen.getByRole("checkbox", { name: "Secret ballots" }));
  const teams = screen.getByRole("checkbox", { name: "Teams only" });
  expect(teams).toHaveAttribute("aria-disabled", "true");
  expect(teams).toHaveAccessibleDescription(/can't be used with Secret ballots/);
  await userEvent.click(teams);
  expect(teams).not.toBeChecked();
  expect(screen.getByText("secret-ballots")).toBeVisible();
});

it("asks nothing for a game with none", () => {
  renderInApp(<ModifierChoice game="low-tide" modifiers={[]} chosen={[]} onChange={() => null} />);
  expect(screen.queryByRole("group")).toBeNull();
  expect(modifiersFor("nonesuch")).toEqual([]);
});

it("has words for every modifier of every game", () => {
  for (const { id: game, modifiers } of builtInGames) {
    const wording = createWording(() => "", game);
    for (const { id } of modifiers) {
      expect(wording.optional(`modifier-${id}`), `${game} ${id}`).toBeDefined();
      expect(wording.help("modifier", id), `${game} ${id}`).toBeDefined();
    }
  }
});
