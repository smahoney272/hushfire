import { createHash } from "node:crypto";
import type { Engine } from "@hushfire/engine/board";

/** The game {@link lantern} has: Folk Werewolf's rules, as a pack that doesn't come with the app. */
export const lanternGame = "lantern-village-green";

/** A pack as the server would send it. */
export function lantern(engine: Engine): { fingerprint: string; document: string } {
  const { pack } = JSON.parse(engine.start("werewolf", 5, 0).save()) as { pack: string };
  const document = pack.replace('"id":"werewolf","licence"', '"id":"lantern","licence"');
  if (document === pack) throw new Error("a compiled pack's id has moved");
  const digest = createHash("sha256").update(document).digest("hex");
  return { fingerprint: `sha256:${digest}`, document };
}

/** The browser's store of answers, which jsdom doesn't have. */
export function fakeCaches() {
  const kept = new Map<string, string>();
  const cache = {
    match: (path: string) =>
      Promise.resolve(kept.has(path) ? new Response(kept.get(path)) : undefined),
    put: async (path: string, answer: Response) => void kept.set(path, await answer.text()),
    delete: (at: string | Request) =>
      Promise.resolve(kept.delete(typeof at === "string" ? at : new URL(at.url).pathname)),
    keys: () =>
      Promise.resolve([...kept.keys()].map((path) => new Request(`https://hushfire.test${path}`))),
  };
  return { kept, caches: { open: () => Promise.resolve(cache) } };
}
