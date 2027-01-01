/**
 * The packs this device keeps, so a board can play their games with no connection
 * (docs/adr/0099-storing-packs.md). Each is the document its fingerprint is of, which never changes. The engine
 * checks that it is before playing it.
 */

const shelfName = "hushfire.packs.v1";

/** The most kept on a device, in characters. Any more are fetched when they're needed. */
export const mostKept = 16 * 1024 * 1024;

const at = (fingerprint: string) => `/api/packs/${encodeURIComponent(fingerprint)}`;

/** Nothing where the browser has nowhere to keep them, as in some private windows. */
async function shelf(): Promise<Cache | undefined> {
  try {
    return typeof caches === "undefined" ? undefined : await caches.open(shelfName);
  } catch {
    return undefined;
  }
}

/** A pack's document, from this device or else the server. Nothing if neither has it. */
export async function takePack(fingerprint: string): Promise<string | undefined> {
  const kept = await (await shelf())?.match(at(fingerprint)).catch(() => undefined);
  if (kept) return kept.text();
  try {
    const answer = await fetch(at(fingerprint), { credentials: "same-origin" });
    return answer.ok ? await answer.text() : undefined;
  } catch {
    return undefined;
  }
}

/** Forgets a document that isn't what it should be, so it's fetched again next time. */
export async function dropPack(fingerprint: string): Promise<void> {
  await (await shelf())?.delete(at(fingerprint)).catch(() => false);
}

/** Keeps these packs on the device, in this order for as long as there's room, and no others. */
export async function keepPacks(fingerprints: readonly string[]): Promise<void> {
  const open = await shelf();
  if (!open) return;
  try {
    const wanted = new Set(fingerprints.map(at));
    for (const request of await open.keys()) {
      const { pathname } = new URL(request.url);
      if (!wanted.has(pathname)) await open.delete(request);
    }
    let size = 0;
    for (const fingerprint of fingerprints) {
      const document = await takePack(fingerprint);
      if (document === undefined) continue;
      size += document.length;
      if (size > mostKept) return;
      if (!(await open.match(at(fingerprint))))
        await open.put(at(fingerprint), new Response(document));
    }
  } catch {
    // No room, so they're fetched when they're needed.
  }
}
