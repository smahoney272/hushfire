import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { loadEngine } from "@hushfire/engine/board";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { RoleRules } from "./RoleRules";
import { createWording } from "./wording";

const bytes = readFileSync(
  resolve(import.meta.dirname, "../../../../packages/engine/pkg/board_bg.wasm"),
);

function show(role: string, load = vi.fn(() => loadEngine(bytes))) {
  const wording = createWording(() => "", "low-tide");
  renderInApp(<RoleRules game="low-tide" role={role} wording={wording} load={load} />);
  return load;
}

const summary = (name: string) =>
  screen.getByText((_, element) => element?.tagName === "SUMMARY" && element.textContent === name);

it("fetches a role's exact rules only once they're opened", async () => {
  const load = show("wardwife");
  expect(load).not.toHaveBeenCalled();
  await userEvent.click(summary("Exact rules: Wardwife"));
  expect(
    await screen.findByText('Put the marker "warded" on A until the night ends.'),
  ).toBeTruthy();
  expect(load).toHaveBeenCalledTimes(1);
  // Only the rules of the role that was asked for.
  expect(screen.queryByText(/drowned/)).toBeNull();
  const results = await axe.run(document.body, { rules: { "color-contrast": { enabled: false } } });
  expect(results.violations.map(({ id }) => id)).toEqual([]);
});

it("says what the words with a meaning of their own mean, for those the rules use", async () => {
  show("wardwife");
  await userEvent.click(summary("Exact rules: Wardwife"));
  await screen.findByText(/marker "warded" on A/);
  await userEvent.click(summary("What these words mean"));
  const meanings = summary("What these words mean").closest("details") ?? document.body;
  const words = within(meanings)
    .getAllByRole("term")
    .map((term) => term.textContent);
  expect(words).toEqual(["Must", "Marker", "Visiting"]);
});

it("says so when the exact rules can't be loaded", async () => {
  show(
    "wardwife",
    vi.fn(() => Promise.reject(new Error("offline"))),
  );
  await userEvent.click(summary("Exact rules: Wardwife"));
  expect((await screen.findByRole("alert")).textContent).toMatch(/didn't load/);
});

it("has the exact rules open for a role with no words of its own", async () => {
  const wording = { ...createWording(() => "", "low-tide"), help: () => undefined };
  const load = () => loadEngine(bytes);
  renderInApp(<RoleRules game="low-tide" role="wardwife" wording={wording} load={load} />);
  expect(await screen.findByText(/marker "warded" on A/)).toBeTruthy();
});
