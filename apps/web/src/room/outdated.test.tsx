import { axeViolations } from "@hushfire/ui/testing";
import { act, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { renderAt } from "../test/render";
import { FakeSocket, latest } from "../test/socket";
import { updatedKey } from "../shared/updating";
import { rememberRoom } from "./keys";

// This instance has rooms on.
vi.mock("../instance", async (original) => {
  const { instance } = await original<typeof import("../instance")>();
  return { instance: { ...instance, rooms: { ...instance.rooms, online: "invite_only" } } };
});

const getRegistration = vi.fn(() => new Promise(() => undefined));

beforeEach(() => {
  localStorage.clear();
  sessionStorage.clear();
  getRegistration.mockClear();
  FakeSocket.all = [];
  vi.stubGlobal("WebSocket", FakeSocket);
  vi.stubGlobal("fetch", () => Promise.reject(new TypeError("offline")));
  Object.defineProperty(navigator, "serviceWorker", {
    configurable: true,
    value: { getRegistration },
  });
  rememberRoom({ room: "abc", key: "k", name: "Ana" });
});
afterEach(() => {
  vi.unstubAllGlobals();
  Reflect.deleteProperty(navigator, "serviceWorker");
});

const tellsWho = async (who: string) => {
  const { container } = await renderAt("/online/abc");
  act(() => {
    latest().open();
    latest().say({ update: { who } });
  });
  return container;
};

it("leaves an app that's as new as it can be with a way to try again", async () => {
  sessionStorage.setItem(updatedKey, String(Date.now()));
  await tellsWho("screen");
  expect(await screen.findByText(/it isn't here yet/)).toBeVisible();
  expect(screen.getByRole("button", { name: "Try again" })).toBeVisible();
  expect(getRegistration).not.toHaveBeenCalled();
});

it("waits for a server that's older than the app", async () => {
  await tellsWho("authority");
  expect(await screen.findByText(/The server is being updated/)).toBeVisible();
  expect(getRegistration).not.toHaveBeenCalled();
});

it("updates an app that's too old by itself, and says their place is saved", async () => {
  const container = await tellsWho("screen");
  expect(await screen.findByText(/^Updating the app\. Your place is saved/)).toBeVisible();
  expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
  expect(getRegistration).toHaveBeenCalledOnce();
  expect(await axeViolations(container)).toEqual([]);
});
