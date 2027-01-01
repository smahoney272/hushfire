import type { SafetyPage } from "./generated/protocol";

/** The safety settings in force, and how they differ from the defaults. Nothing if they can't be read. */
export async function fetchSafety(): Promise<SafetyPage | undefined> {
  try {
    const response = await fetch("/api/safety");
    return response.ok ? ((await response.json()) as SafetyPage) : undefined;
  } catch {
    // No connection, or something other than the server answered.
    return undefined;
  }
}
