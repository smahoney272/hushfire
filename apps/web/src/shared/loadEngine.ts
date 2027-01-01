import type { Engine } from "@hushfire/engine/board";

/** Loads the engine. Tests give their own. */
export type LoadEngine = () => Promise<Engine>;

/** The engine, fetched when it's first needed and kept for offline use. */
export const loadOnDevice: LoadEngine = async () =>
  (await import("@hushfire/engine/board")).loadEngine();
