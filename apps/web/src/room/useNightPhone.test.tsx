import type { Night } from "@hushfire/engine";
import { render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { designed, type Settings } from "../settings/settings";
import { SettingsProvider } from "../settings/SettingsProvider";
import { useNightPhone } from "./useNightPhone";

const settings: Settings = { ...designed, theme: "day" };
const slot = (at: number, more: Partial<Night> = {}): Night => ({
  number: 1,
  slot: at,
  slots: 3,
  roles: [],
  planning: false,
  ...more,
});

function Phone({ atTable = true, night }: { atTable?: boolean; night?: Night | undefined }) {
  useNightPhone(atTable, night);
  return null;
}

const vibrate = vi.fn(() => true);
const theme = () => document.documentElement.dataset.theme;

function show(first: Night | undefined, change: Partial<Settings> = {}, atTable = true) {
  const phone = (night: Night | undefined) => (
    <SettingsProvider defaults={{ ...settings, ...change }}>
      <Phone atTable={atTable} night={night} />
    </SettingsProvider>
  );
  const { rerender } = render(phone(first));
  return (night: Night | undefined) => rerender(phone(night));
}

describe("a phone at a real table", () => {
  beforeEach(() => {
    localStorage.clear();
    vibrate.mockClear();
    Object.defineProperty(navigator, "vibrate", { value: vibrate, configurable: true });
  });
  afterEach(() => {
    Reflect.deleteProperty(navigator, "vibrate");
  });

  it("goes dark for the night and back in the morning", () => {
    const next = show(undefined);
    expect(theme()).toBe("day");
    next(slot(1));
    expect(theme()).toBe("night");
    next(undefined);
    expect(theme()).toBe("day");
  });

  it("buzzes once as each part of the night starts, and not in the morning", () => {
    const next = show(undefined);
    next(slot(1));
    next(slot(1, { roles: ["seer"] }));
    expect(vibrate).toHaveBeenCalledTimes(1);
    next(slot(2));
    expect(vibrate).toHaveBeenCalledTimes(2);
    next(undefined);
    expect(vibrate).toHaveBeenCalledTimes(2);
  });

  it("doesn't buzz alone when it's reloaded in the middle of the night", () => {
    show(slot(2));
    expect(vibrate).not.toHaveBeenCalled();
    expect(theme()).toBe("night");
  });

  it("does neither when it's turned off, or online", () => {
    const off = show(undefined, { dim: "off", buzz: "off" });
    off(slot(1));
    expect(theme()).toBe("day");
    const online = show(undefined, {}, false);
    online(slot(1));
    expect(theme()).toBe("day");
    expect(vibrate).not.toHaveBeenCalled();
  });

  it("carries on where a phone can't buzz", () => {
    Reflect.deleteProperty(navigator, "vibrate");
    show(undefined)(slot(1));
    expect(theme()).toBe("night");
  });
});
