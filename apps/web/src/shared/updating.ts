/** Changing to the newest version of the app, when the server says this one is too old to carry on. */
import { useEffect, useState } from "react";

/** When this tab last updated by itself. */
export const updatedKey = "hushfire.updated.v1";

/** How soon it can again, in milliseconds. If the new version isn't there yet, reloading over and over won't help. */
const AGAIN = 5 * 60_000;

/** The longest it waits for the new version to download, in milliseconds. */
const DOWNLOAD = 60_000;

const stages: ServiceWorkerState[] = ["installing", "installed", "activating", "activated"];

/** Waits for a new version to be at least this far along, or to have failed. */
const reaches = (worker: ServiceWorker, wanted: ServiceWorkerState) =>
  new Promise<void>((resolve) => {
    const look = () => {
      if (worker.state !== "redundant" && stages.indexOf(worker.state) < stages.indexOf(wanted))
        return;
      worker.removeEventListener("statechange", look);
      resolve();
    };
    worker.addEventListener("statechange", look);
    look();
  });

/** Downloads the newest version and has it take over. The browser keeps the app, so reloading alone gives the old one. */
async function takeNewest() {
  if (!("serviceWorker" in navigator)) return;
  const kept = await navigator.serviceWorker.getRegistration();
  if (!kept) return;
  await kept.update();
  const newest = kept.installing ?? kept.waiting;
  if (!newest) return;
  await reaches(newest, "installed");
  newest.postMessage({ type: "SKIP_WAITING" });
  await reaches(newest, "activated");
}

let going: Promise<void> | undefined;

/** Updates the app and reloads it. It reloads even if there's nothing newer, which tries the server again. */
export function updateApp(reload = () => window.location.reload()): Promise<void> {
  going ??= (async () => {
    sessionStorage.setItem(updatedKey, String(Date.now()));
    const late = new Promise<void>((resolve) => setTimeout(resolve, DOWNLOAD));
    // With no connection, what's here is all there is.
    await Promise.race([takeNewest().catch(() => undefined), late]);
    going = undefined;
    reload();
  })();
  return going;
}

/** Whether it's been long enough since this tab last updated by itself. */
export const canUpdate = (now = Date.now()) =>
  !(now - Number(sessionStorage.getItem(updatedKey) ?? 0) < AGAIN);

/** Updates the app by itself once it's `old`. Returns whether that's happening, or it was tried a moment ago to no avail. */
export function useUpdating(old: boolean): boolean {
  const [able] = useState(() => canUpdate());
  useEffect(() => {
    if (old && able) void updateApp();
  }, [old, able]);
  return old && able;
}
