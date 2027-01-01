// How big the rules engine may be as WebAssembly. `pnpm build:engine` fails when it's over, so growth is
// a choice somebody makes in a pull request.
import { brotliCompressSync, constants } from "node:zlib";

const KB = 1024;

/**
 * The largest file the app keeps for playing offline (`apps/web/vite.config.ts` uses this too). A
 * bigger engine would still build, and the in-person game would stop working without a connection.
 * It carries the text of every built-in pack, and grew by a quarter of a megabyte when each family of
 * games got a test pack.
 */
export const OFFLINE_LIMIT = 4352 * KB;

/** The most a phone may have to download, compressed. */
export const DOWNLOAD_LIMIT = 900 * KB;

const inKb = (bytes: number) => `${Math.ceil(bytes / KB).toLocaleString("en")} KB`;

/** In bytes: as it is, and compressed as a phone downloads it. */
export interface Size {
  whole: number;
  download: number;
}

export function measure(wasm: Uint8Array): Size {
  const params = { [constants.BROTLI_PARAM_QUALITY]: 9 };
  return { whole: wasm.length, download: brotliCompressSync(wasm, { params }).length };
}

/** The sizes in words, and what's over its limit, if anything is. */
export function check({ whole, download }: Size): { says: string; over: string[] } {
  const over: string[] = [];
  if (whole > OFFLINE_LIMIT) {
    over.push(`It's ${inKb(whole)}, over the ${inKb(OFFLINE_LIMIT)} the app can keep offline.`);
  }
  if (download > DOWNLOAD_LIMIT) {
    over.push(`It's a ${inKb(download)} download, over the limit of ${inKb(DOWNLOAD_LIMIT)}.`);
  }
  return { says: `The engine is ${inKb(whole)}, a ${inKb(download)} download.`, over };
}
