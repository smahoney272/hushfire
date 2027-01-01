import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { canUpdate, updateApp, updatedKey } from "./updating";

/** A new version of the app, which moves along when the test or the page tells it to. */
class NewVersion extends EventTarget {
  state = "installing";
  told: unknown[] = [];
  becomes(state: string) {
    this.state = state;
    this.dispatchEvent(new Event("statechange"));
  }
  postMessage(message: unknown) {
    this.told.push(message);
    this.becomes("activated");
  }
}

const serve = (registration: unknown) =>
  Object.defineProperty(navigator, "serviceWorker", {
    configurable: true,
    value: { getRegistration: () => Promise.resolve(registration) },
  });

const settled = () => new Promise((resolve) => setTimeout(resolve, 0));

beforeEach(() => sessionStorage.clear());
afterEach(() => {
  Reflect.deleteProperty(navigator, "serviceWorker");
  vi.useRealTimers();
});

it("reloads only once the new version has taken over", async () => {
  const installing = new NewVersion();
  serve({ update: () => Promise.resolve(), installing, waiting: null });
  const reload = vi.fn();
  const updating = updateApp(reload);
  await settled();
  expect(installing.told).toEqual([]);
  expect(reload).not.toHaveBeenCalled();
  installing.becomes("installed");
  await updating;
  expect(installing.told).toEqual([{ type: "SKIP_WAITING" }]);
  expect(reload).toHaveBeenCalledOnce();
});

it("takes one that had already downloaded", async () => {
  const waiting = new NewVersion();
  waiting.state = "installed";
  serve({ update: () => Promise.resolve(), installing: null, waiting });
  const reload = vi.fn();
  await updateApp(reload);
  expect(waiting.told).toHaveLength(1);
  expect(reload).toHaveBeenCalledOnce();
});

it("reloads anyway when there's nothing newer, no connection, or nothing kept", async () => {
  for (const registration of [
    { update: () => Promise.resolve(), installing: null, waiting: null },
    { update: () => Promise.reject(new TypeError("offline")) },
    undefined,
  ]) {
    serve(registration);
    const reload = vi.fn();
    await updateApp(reload);
    expect(reload).toHaveBeenCalledOnce();
  }
});

it("doesn't wait for ever for a download", async () => {
  vi.useFakeTimers();
  serve({ update: () => new Promise(() => undefined) });
  const reload = vi.fn();
  const updating = updateApp(reload);
  await vi.advanceTimersByTimeAsync(60_000);
  await updating;
  expect(reload).toHaveBeenCalledOnce();
});

it("updates by itself only once in a while, so it can't reload over and over", async () => {
  expect(canUpdate()).toBe(true);
  serve(undefined);
  await updateApp(vi.fn());
  expect(canUpdate()).toBe(false);
  const at = Number(sessionStorage.getItem(updatedKey));
  expect(canUpdate(at + 4 * 60_000)).toBe(false);
  expect(canUpdate(at + 5 * 60_000)).toBe(true);
});
