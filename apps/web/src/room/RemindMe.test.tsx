import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { now } from "../board/Countdown";
import { save } from "../shared/save";
import { renderInApp } from "../test/render";
import { RemindMe } from "./RemindMe";

vi.mock("../shared/save", () => ({ save: vi.fn() }));

const room = "k7f2m9q4x8w3";
const lasting = (hours: number) => ({
  id: "day-timer",
  left: hours * 3600,
  endsAt: now() + hours * 3600,
});

beforeEach(() => vi.mocked(save).mockClear());
afterEach(() => vi.restoreAllMocks());

it("saves a reminder that says nothing of the game and doesn't lead into the room", async () => {
  const { container } = renderInApp(<RemindMe timer={lasting(48)} room={room} />);
  expect(await axeViolations(container)).toEqual([]);
  await userEvent.click(screen.getByRole("button", { name: "Remind me with my calendar" }));
  const [file = "", type, name] = vi.mocked(save).mock.lastCall ?? [];
  expect(type).toContain("text/calendar");
  expect(name).toBe("reminder.ics");
  expect(file).toContain("BEGIN:VALARM");
  expect(file).toContain("TRIGGER:-PT60M");
  // Lines are folded, so a link could be split over two.
  expect(file.replace(/\r\n[ \t]/g, "")).not.toContain(room);
});

it("isn't offered for a short timer or a paused one", () => {
  renderInApp(<RemindMe timer={lasting(0.1)} room={room} />);
  renderInApp(<RemindMe timer={{ ...lasting(48), endsAt: null }} room={room} />);
  expect(screen.queryByRole("button")).toBeNull();
});
