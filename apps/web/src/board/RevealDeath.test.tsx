import type { FactValue } from "@hushfire/engine";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { describe, expect, it } from "vitest";
import { renderInApp } from "../test/render";
import { deathHidden, deathUntold, RevealDeath } from "./RevealDeath";

const noViolations = async () => {
  const results = await axe.run(document.body, {
    rules: { "color-contrast": { enabled: false } },
  });
  expect(results.violations).toEqual([]);
};

describe("a death an ability hid", () => {
  it("is one whose hidden-death fact holds a record, until it's revealed", () => {
    const alive: FactValue = { fact: "alive", value: { "yes-no": false } };
    const record: FactValue = {
      fact: "hidden-death",
      value: { map: { cause: { name: "mist" }, victim: { name: "not-told" } } },
    };
    expect(deathHidden([alive, record])).toBe(true);
    expect(deathHidden([alive, { fact: "hidden-death", value: "nothing" }])).toBe(false);
    expect(deathHidden([alive])).toBe(false);
  });

  it("is revealed only once the Narrator confirms, by keyboard", async () => {
    const user = userEvent.setup();
    const revealed: string[] = [];
    renderInApp(<RevealDeath name="Cai" onReveal={() => revealed.push("Cai")} />);
    const reveal = screen.getByRole("button", { name: "Tell everyone Cai has died" });
    reveal.focus();
    await user.keyboard("{Enter}");
    const sure = screen.getByRole("group", {
      name: "Tell everyone that Cai has died? Cai learns it too.",
    });
    expect(sure).toBeTruthy();
    // Focus moves to the answer, and nothing is told yet.
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Yes, tell everyone" }));
    expect(revealed).toEqual([]);
    await noViolations();
    // Keeping it hidden puts focus back on the button.
    await user.click(screen.getByRole("button", { name: "No, keep it hidden" }));
    expect(revealed).toEqual([]);
    expect(document.activeElement).toBe(
      screen.getByRole("button", { name: "Tell everyone Cai has died" }),
    );
    await user.keyboard("{Enter}");
    await user.keyboard("{Enter}");
    expect(revealed).toEqual(["Cai"]);
    await noViolations();
  });
});

it("offers to tell of a death nobody has heard of, once the night is over", () => {
  expect(deathUntold(false, true, false)).toBe(true);
  expect(deathUntold(false, true, true)).toBe(false);
  expect(deathUntold(false, false, false)).toBe(false);
  expect(deathUntold(true, true, false)).toBe(false);
});
