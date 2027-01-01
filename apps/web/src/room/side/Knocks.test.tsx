import { render, screen, waitFor } from "@testing-library/react";
import { I18nextProvider } from "react-i18next";
import { afterEach, beforeEach, expect, it } from "vitest";
import { createI18n } from "../../i18n";
import { designed, type MotionPreference } from "../../settings/settings";
import { SettingsProvider } from "../../settings/SettingsProvider";
import { mockMoving } from "../../test/moving";
import type { SideRoom } from "../generated/protocol";
import { Knocks } from "./Knocks";

let moving: ReturnType<typeof mockMoving>;
beforeEach(() => {
  localStorage.clear();
  moving = mockMoving();
});
afterEach(() => moving.stop());

const names = ["Ana", "Ben", "Cai"];

function show(motion: MotionPreference = "full") {
  const i18n = createI18n("Lantern Club", "en");
  const at = (change: Partial<SideRoom>) => (
    <I18nextProvider i18n={i18n}>
      <SettingsProvider defaults={{ ...designed, motion }}>
        <Knocks
          room={{ number: 1, seats: [0, 1], door: "knock", you: "inside", ...change }}
          seatName={(seat) => names[seat] ?? ""}
          go={() => undefined}
        />
      </SettingsProvider>
    </I18nextProvider>
  );
  const { container, rerender } = render(at({}));
  return {
    hear: (change: Partial<SideRoom>) => rerender(at(change)),
    door: () => container.querySelector(".door"),
  };
}
const knocking = (waiting = false) => ({ knocks: [{ seat: 2, waiting }] });

it("raps three times, and hangs a tag on the door for someone who waits", () => {
  const { hear, door } = show();
  hear(knocking());
  expect(moving.moved.filter(({ element }) => element.matches(".door__rap"))).toHaveLength(3);
  // The answers are there from the first rap.
  expect(screen.getByRole("button", { name: "Let Cai in" })).toBeEnabled();
  expect(door()?.querySelector(".door__tag")).toBeNull();
  hear(knocking(true));
  expect(door()?.querySelector(".door__tag")).toHaveTextContent("Just a moment");
  expect(moving.has("door__tag")).toBe(true);
});

it("swings open for whoever comes in, then goes", async () => {
  const { hear, door } = show();
  hear(knocking());
  hear({ seats: [0, 1, 2] });
  expect(screen.queryByRole("group")).toBeNull();
  expect(door()).toHaveAttribute("data-answered", "in");
  moving.finish();
  await waitFor(() => expect(door()).toBeNull());
});

it("goes dark for whoever is turned away, and leaves nothing with motion off", () => {
  const { hear, door } = show();
  hear(knocking());
  hear({});
  expect(door()).toHaveAttribute("data-answered", "away");
  const still = show("off");
  still.hear(knocking());
  expect(still.door()).not.toBeNull();
  still.hear({});
  expect(still.door()).toBeNull();
});
