import type { Night } from "@hushfire/engine";
import { render } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { designed, type MotionPreference } from "../settings/settings";
import { SettingsProvider } from "../settings/SettingsProvider";
import { mockMoving } from "../test/moving";
import { useWake } from "./useWake";

let moving: ReturnType<typeof mockMoving>;
beforeEach(() => {
  localStorage.clear();
  moving = mockMoving();
});
afterEach(() => moving.stop());

const slot = (at: number, number = 1, roles: string[] = []): Night => ({
  number,
  slot: at,
  slots: 3,
  roles,
  planning: false,
});

function Asked({ night }: { night: Night | undefined }) {
  return <section ref={useWake(night)} />;
}

function show(first: Night | undefined, motion: MotionPreference = "full") {
  const at = (night: Night | undefined) => (
    <SettingsProvider defaults={{ ...designed, motion }}>
      <Asked night={night} />
    </SettingsProvider>
  );
  const { rerender } = render(at(first));
  return (night: Night | undefined) => rerender(at(night));
}

it("opens as the night moves on, whatever its player is asked", () => {
  const next = show(undefined);
  // The night falling is a moment of its own.
  next(slot(1));
  expect(moving.moved).toHaveLength(0);
  next(slot(2));
  expect(moving.moved).toHaveLength(1);
  // Learning whose turn it is isn't the night moving on.
  next(slot(2, 1, ["seer"]));
  expect(moving.moved).toHaveLength(1);
  next(slot(3));
  expect(moving.moved).toHaveLength(2);
  next(undefined);
  expect(moving.moved).toHaveLength(2);
});

it("stays still for someone who comes back, and with motion off", () => {
  show(slot(2));
  const off = show(slot(1), "off");
  off(slot(2));
  expect(moving.moved).toHaveLength(0);
});

it("only fades in Calm", () => {
  show(slot(1), "calm")(slot(2));
  expect(moving.moved.map(({ frames }) => frames)).toEqual([{ opacity: [0, 1] }]);
});
