import { act, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { designed, type TimeTelling } from "../settings/settings";
import { SettingsProvider } from "../settings/SettingsProvider";
import { renderInApp } from "../test/render";
import { Countdown, now } from "./Countdown";

beforeEach(() => {
  localStorage.clear();
  vi.useFakeTimers();
});
afterEach(() => vi.useRealTimers());

/** What's read out over the last 125 seconds of a timer. */
function heard(time: TimeTelling): string[] {
  const timer = { id: "vote", left: 125, endsAt: now() + 125 };
  renderInApp(
    <SettingsProvider defaults={{ ...designed, time }}>
      <Countdown timer={timer} />
    </SettingsProvider>,
  );
  const said: string[] = [];
  for (let second = 0; second < 126; second += 1) {
    act(() => {
      vi.advanceTimersByTime(1000);
    });
    const { textContent } = screen.getByRole("status");
    if (textContent && textContent !== said.at(-1)) said.push(textContent);
  }
  return said.map((text) => text.replace(/ seconds? left\./, ""));
}

it("says when a long one ends and how long that is in words", () => {
  const ends = Date.UTC(2027, 0, 6, 19, 30) / 1000;
  vi.setSystemTime((ends - 51 * 3600 - 2) * 1000);
  renderInApp(<Countdown timer={{ id: "day-timer", left: 72 * 3600, endsAt: ends }} />);
  expect(screen.getByRole("timer")).toHaveTextContent("2 days, 3 hours");
  const when = new Intl.DateTimeFormat("en", { dateStyle: "medium", timeStyle: "short" });
  expect(screen.getByText(`Ends ${when.format(ends * 1000)}, your time`)).toBeVisible();
  // A day before, and an hour before.
  const passes = (seconds: number) => {
    act(() => {
      vi.setSystemTime(Date.now() + (seconds - 1) * 1000);
      vi.advanceTimersByTime(1000);
    });
    return screen.getByRole("status").textContent;
  };
  expect(passes(27 * 3600 + 2)).toBe("1 day left.");
  expect(passes(23 * 3600)).toBe("1 hour left.");
  passes(1);
  expect(screen.getByRole("timer")).toHaveTextContent("59:59");
  expect(screen.queryByText(/^Ends /)).toBeNull();
});

it("warns at a minute and at ten seconds", () => {
  expect(heard("warnings")).toEqual(["60", "10"]);
});

it("reads the time out more often for whoever asks", () => {
  const last = ["10", "9", "8", "7", "6", "5", "4", "3", "2", "1"];
  expect(heard("often")).toEqual(["120", "60", "30", ...last]);
});

it("stays quiet for whoever would rather not hear it, and still shows it", () => {
  expect(heard("never")).toEqual([]);
  expect(screen.getByRole("timer")).toHaveTextContent("0:00");
});
