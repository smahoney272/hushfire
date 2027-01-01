import { afterEach, expect, it, vi } from "vitest";
import { deviceStore, gameKey } from "./storage";

const game = { board: "the board", names: ["Ana", "Ben"] };

/** An IndexedDB on a disk too busy to finish writing until it's told to. */
function busyDisk() {
  const writes: { put: string; done: () => void }[] = [];
  const transaction = () => {
    const writing: { oncomplete?: () => void } = {};
    const put = (text: string) => writes.push({ put: text, done: () => writing.oncomplete?.() });
    return Object.assign(writing, { objectStore: () => ({ put }) });
  };
  const open = () => {
    const opening: { onsuccess?: () => void; result: object } = { result: { transaction } };
    queueMicrotask(() => opening.onsuccess?.());
    return opening;
  };
  vi.stubGlobal("indexedDB", { open });
  return writes;
}

afterEach(() => {
  vi.unstubAllGlobals();
  localStorage.clear();
});

it("reopens a game at once, without waiting for its last step to reach IndexedDB", async () => {
  const writes = busyDisk();
  const text = JSON.stringify(game);
  localStorage.setItem(gameKey, text);
  const waited = new Promise((resolve) => setTimeout(() => resolve("still waiting"), 500));
  expect(await Promise.race([deviceStore().load(), waited])).toEqual(game);
  // The step stays in localStorage until IndexedDB has it.
  await vi.waitFor(() => expect(writes.map(({ put }) => put)).toEqual([text]));
  expect(localStorage.getItem(gameKey)).toBe(text);
  writes[0]?.done();
  await vi.waitFor(() => expect(localStorage.getItem(gameKey)).toBeNull());
});
