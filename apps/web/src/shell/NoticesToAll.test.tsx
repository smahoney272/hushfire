import { axeViolations } from "@hushfire/ui/testing";
import { act, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Notices } from "../console/generated/protocol";
import { instance } from "../instance";
import { renderAt } from "../test/render";

const friday = { id: "one", words: "Games night is on Friday.", ends: null };
const { accounts } = structuredClone(instance);
/** What the server says now, or nothing if it doesn't answer. */
let told: unknown;
let asked = 0;

const say = (notices: Partial<Notices>) => {
  told = { announcement: null, restart: null, ...notices };
};
const later = (minutes: number) => act(() => vi.advanceTimersByTimeAsync(minutes * 60_000));
const heard = () => screen.getAllByRole("status").map((status) => status.textContent);

beforeEach(() => {
  localStorage.clear();
  asked = 0;
  instance.accounts = { ...accounts, methods: ["passkey"] };
  vi.useFakeTimers({ shouldAdvanceTime: true });
  vi.stubGlobal("fetch", (path: string) => {
    if (path !== "/api/notices") return Promise.reject(new Error("offline"));
    asked += 1;
    return told === undefined
      ? Promise.reject(new Error("offline"))
      : Promise.resolve(Response.json(told));
  });
});
afterEach(() => {
  instance.accounts = accounts;
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("what operators tell everyone", () => {
  it("shows an announcement until it's hidden, and the next one again", async () => {
    say({ announcement: friday });
    const { container, unmount } = await renderAt("/settings");
    expect(await screen.findByText(friday.words, { selector: "p" })).toBeVisible();
    expect(screen.getByRole("region", { name: "Notices" })).toHaveTextContent(friday.words);
    await waitFor(() => expect(heard()).toContain(friday.words));
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Hide this announcement" }));
    expect(screen.queryByText(friday.words, { selector: "p" })).toBeNull();
    expect(screen.getByRole("main")).toHaveFocus();
    unmount();

    await renderAt("/settings");
    await waitFor(() => expect(asked).toBeGreaterThan(1));
    expect(screen.queryByText(friday.words, { selector: "p" })).toBeNull();
    say({ announcement: { ...friday, id: "two", words: "It's on Saturday." } });
    await later(1);
    expect(await screen.findByText("It's on Saturday.", { selector: "p" })).toBeVisible();
  });

  it("counts down to a restart, and says so only now and then", async () => {
    say({ restart: { id: "r", seconds: 600 } });
    await renderAt("/settings");
    expect(await screen.findByText(/restarts in 10 minutes/, { selector: "p" })).toBeVisible();
    await waitFor(() => expect(heard().join()).toMatch(/in 10 minutes/));
    // The server's answer keeps up with the time.
    say({ restart: { id: "r", seconds: 420 } });
    await later(3);
    expect(screen.getByText(/restarts in [67] minutes/, { selector: "p" })).toBeVisible();
    expect(heard().join()).toMatch(/in 10 minutes/);
    say({ restart: { id: "r", seconds: 290 } });
    await later(1);
    await waitFor(() => expect(heard().join()).toMatch(/in 5 minutes/));

    // The server goes down, and the notice stays until it's back.
    told = undefined;
    await later(6);
    expect(screen.getByText(/is restarting now/, { selector: "p" })).toBeVisible();
    say({});
    await later(1);
    await waitFor(() => expect(screen.queryByText(/is restarting/, { selector: "p" })).toBeNull());
  });

  it("stops saying it's restarting if the server never comes back", async () => {
    say({ restart: { id: "r", seconds: 30 } });
    await renderAt("/settings");
    expect(await screen.findByText(/in about a minute/, { selector: "p" })).toBeVisible();
    told = undefined;
    await later(20);
    expect(screen.queryByText(/is restarting/, { selector: "p" })).toBeNull();
  });

  it("shows nothing if something else answers, or there's no console to say it from", async () => {
    told = { hello: "from a hotel's Wi-Fi" };
    const { unmount } = await renderAt("/settings");
    await waitFor(() => expect(asked).toBeGreaterThan(0));
    expect(screen.queryByText(/restart/)).toBeNull();
    unmount();
    asked = 0;
    instance.accounts = { ...accounts, methods: [] };
    await renderAt("/settings");
    await later(2);
    expect(asked).toBe(0);
  });
});
