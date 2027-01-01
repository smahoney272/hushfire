import type { Decision } from "@hushfire/engine";
import type { Action } from "@hushfire/engine/board";
import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import type { Wording } from "../game/wording";
import { renderInApp } from "../test/render";
import { Decisions } from "./Decisions";

const choices: Decision["choices"] = ["narrator", "random", "true-when-allowed", "most-misleading"];
const decisions: Decision[] = [
  { ability: "bearing", roles: ["compass-woman"], by: "narrator", from: "pack", choices },
  { ability: "count", roles: ["stray"], by: "random", from: "game", choices },
];
const wording = {
  name: (_: string, name: string) => name,
  list: (items: string[]) => items.join(" and "),
} as Wording;

function shown(all = decisions) {
  const act = vi.fn<(action: Action) => void>();
  renderInApp(<Decisions decisions={all} wording={wording} act={act} />);
  return act;
}

it("hands an ability's answers over, changing nothing else", async () => {
  const act = shown();
  const who = screen.getByRole("combobox", { name: "compass-woman" });
  expect(who).toHaveValue("narrator");
  expect(who).toHaveAccessibleDescription("This is the game's own setting.");
  await userEvent.selectOptions(who, "The answer furthest from the truth");
  expect(act).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole("button", { name: "Save who decides" }));
  expect(act).toHaveBeenCalledExactlyOnceWith({
    "set-deciders": { deciders: { bearing: "most-misleading" } },
  });
  expect(screen.getByText("Saved. It counts from the next answer.")).toBeVisible();
  expect(await axeViolations(document.body)).toEqual([]);
});

it("sends nothing when nothing changed", async () => {
  const act = shown();
  expect(screen.getByRole("combobox", { name: "stray" })).toHaveAccessibleDescription(
    "This was changed during this game.",
  );
  await userEvent.click(screen.getByRole("button", { name: "Save who decides" }));
  expect(act).not.toHaveBeenCalled();
  expect(screen.getByText("Nothing has changed.")).toBeVisible();
});

it("offers only what suits the ability, and tells one role's abilities apart", () => {
  const [first, second] = decisions as [Decision, Decision];
  shown([
    { ...first, choices: ["narrator", "random"] },
    { ...second, roles: ["compass-woman", "stray"] },
  ]);
  const own = screen.getByRole("combobox", { name: "compass-woman: bearing" });
  expect(own.querySelectorAll("option")).toHaveLength(2);
  expect(screen.getByRole("combobox", { name: "compass-woman and stray: count" })).toBeVisible();
});
