import type { Night } from "@hushfire/engine";
import { render, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it } from "vitest";
import { I18nextProvider } from "react-i18next";
import { createI18n } from "../i18n";
import { designed, type MotionPreference } from "../settings/settings";
import { SettingsProvider } from "../settings/SettingsProvider";
import { mockMoving } from "../test/moving";
import { NightFalls } from "./NightFalls";

let moving: ReturnType<typeof mockMoving>;
beforeEach(() => {
  localStorage.clear();
  moving = mockMoving();
});
afterEach(() => moving.stop());

const night = (number: number, slot = 1): Night => ({
  number,
  slot,
  slots: 3,
  roles: [],
  planning: false,
});

function show(first: Night | undefined, motion: MotionPreference = "full", ready = true) {
  const i18n = createI18n("Lantern Club", "en");
  const at = (now: Night | undefined, known: boolean) => (
    <I18nextProvider i18n={i18n}>
      <SettingsProvider defaults={{ ...designed, motion }}>
        <NightFalls ready={known} night={now} />
      </SettingsProvider>
    </I18nextProvider>
  );
  const { container, rerender } = render(at(first, ready));
  return {
    next: (now: Night | undefined) => rerender(at(now, true)),
    cover: () => container.querySelector(".night-falls"),
  };
}

it("falls once as each night begins, and is gone when it's over", async () => {
  const { next, cover } = show(undefined);
  expect(cover()).toBeNull();
  next(night(1));
  // It's told in words by the screen itself.
  expect(cover()).toHaveAttribute("aria-hidden", "true");
  moving.finish();
  await waitFor(() => expect(cover()).toBeNull());
  next(night(1, 2));
  expect(cover()).toBeNull();
  next(undefined);
  expect(cover()).toBeNull();
  next(night(2));
  expect(cover()).not.toBeNull();
});

it("is skipped by any press", async () => {
  const { next, cover } = show(undefined);
  next(night(1));
  await userEvent.keyboard("{Escape}");
  await waitFor(() => expect(cover()).toBeNull());
});

it("doesn't fall again for someone who comes back during it", () => {
  const { next, cover } = show(undefined, "full", false);
  next(night(1));
  expect(cover()).toBeNull();
});

it("only fades in Calm, and does nothing with motion off", () => {
  show(undefined, "calm").next(night(1));
  expect(moving.moved.map(({ frames }) => Object.keys(frames))).toEqual([["opacity"]]);
  const still = show(undefined, "off");
  still.next(night(1));
  expect(still.cover()).toBeNull();
});
