/** What an overlay for a stream can show, in the order it's shown. */
export const overlayParts = ["phase", "news", "time", "votes", "seats"] as const;

/** One part of it. */
export type OverlayPart = (typeof overlayParts)[number];

/** What an overlay's address says to show. All of it, if it doesn't say. */
export interface OverlayShown {
  show?: string;
}

/** Reads it from the address. Anything else there is left out. */
export const overlayInSearch = ({ show }: Record<string, unknown>): OverlayShown =>
  typeof show === "string" ? { show } : {};

/** The parts an address names. */
export function partsIn(show: string | undefined): readonly OverlayPart[] {
  if (show === undefined) return overlayParts;
  const named = show.split(".");
  return overlayParts.filter((part) => named.includes(part));
}

/**
 * The address of an overlay, for whoever watches a room. Their key is in its fragment, which a browser never sends to a
 * server.
 */
export function overlayAddress(link: string, key: string, parts: readonly OverlayPart[]): string {
  const show = parts.length === overlayParts.length ? "" : `?show=${parts.join(".")}`;
  return `${window.location.origin}/watch/${link}/overlay${show}#${key}`;
}

/** Whether a page is an overlay, which has nothing of the app around it. */
export const isOverlay = (path: string) => /^\/watch\/[^/]+\/overlay\/?$/.test(path);
