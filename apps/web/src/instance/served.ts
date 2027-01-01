/**
 * What the server put in the page. A release of the app belongs to no instance until a server serves it: the
 * server writes the instance's public settings into the page (docs/adr/0172-serving-the-app.md).
 */
import type { InstanceConfig } from "./schema";

/** The element the server writes them in. */
export const dataId = "instance-data";

export interface Served {
  instance: InstanceConfig;
  /** The instance's own words, as the Fluent file for each language. */
  copy: Record<string, string>;
}

/** Reads them from the page. A release that no server has been through can't start. */
export function served(page: Document = document): Served {
  const found = page.getElementById(dataId)?.textContent;
  if (!found) throw new Error("This app has to be served by its server, which says whose it is.");
  return JSON.parse(found) as Served;
}

const allowedProtocols = new Set(["https:", "http:", "mailto:"]);

/** Returns a normalised link if its scheme is safe for navigation, or `undefined` otherwise. */
export function safeLink(url: string | undefined): string | undefined {
  if (!url) return undefined;
  try {
    const parsed = new URL(url);
    return allowedProtocols.has(parsed.protocol) ? parsed.href : undefined;
  } catch {
    return undefined;
  }
}
