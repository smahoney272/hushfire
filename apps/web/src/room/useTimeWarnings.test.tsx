import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { now, type Clock } from "../board/Countdown";
import { designed, type TimeWarning } from "../settings/settings";
import { SettingsProvider } from "../settings/SettingsProvider";
import { renderInApp } from "../test/render";
import { useTimeWarnings } from "./useTimeWarnings";

const vibrate = vi.fn();
const played = vi.fn();

class Sound {
  currentTime = 0;
  destination = {};
  createOscillator() {
    const note = { frequency: {}, connect: () => note, start: played, stop: vi.fn() };
    return { ...note, connect: (to: unknown) => to, addEventListener: vi.fn() };
  }
  createGain() {
    const gain = { setValueAtTime: vi.fn(), linearRampToValueAtTime: vi.fn() };
    return { gain, connect: (to: unknown) => to };
  }
}

beforeEach(() => {
  localStorage.clear();
  vi.useFakeTimers();
  vi.stubGlobal("AudioContext", Sound);
  Object.defineProperty(navigator, "vibrate", { value: vibrate, configurable: true });
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vibrate.mockReset();
  played.mockReset();
  Reflect.deleteProperty(navigator, "vibrate");
});

function Warned({ timer }: { timer: Clock }) {
  useTimeWarnings(timer);
  return null;
}

const show = (warns: TimeWarning, timer: Clock) =>
  renderInApp(
    <SettingsProvider defaults={{ ...designed, warns }}>
      <Warned timer={timer} />
    </SettingsProvider>,
  );

it("beeps and buzzes once at a minute, and twice at ten seconds", () => {
  show("both", { id: "vote", left: 90, endsAt: now() + 90 });
  vi.advanceTimersByTime(29_000);
  expect(vibrate).not.toHaveBeenCalled();
  vi.advanceTimersByTime(1000);
  expect(vibrate).toHaveBeenCalledTimes(1);
  expect(played).toHaveBeenCalledTimes(1);
  vi.advanceTimersByTime(60_000);
  expect(vibrate).toHaveBeenCalledTimes(2);
  expect(played).toHaveBeenCalledTimes(3);
});

it("does only what the device's settings say", () => {
  const ends = () => ({ id: "vote", left: 90, endsAt: now() + 90 });
  show("sound", ends());
  vi.advanceTimersByTime(90_000);
  expect(vibrate).not.toHaveBeenCalled();
  expect(played).toHaveBeenCalledTimes(3);
  show("buzz", ends());
  vi.advanceTimersByTime(90_000);
  expect(vibrate).toHaveBeenCalledTimes(2);
  expect(played).toHaveBeenCalledTimes(3);
  show("off", ends());
  vi.advanceTimersByTime(90_000);
  expect(vibrate).toHaveBeenCalledTimes(2);
});

it("says nothing of a paused one", () => {
  show("both", { id: "vote", left: 90, endsAt: null });
  vi.advanceTimersByTime(90_000);
  expect(vibrate).not.toHaveBeenCalled();
});
