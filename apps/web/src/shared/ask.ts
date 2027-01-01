/** What the server answered: what was asked for, or its refusal, if it gave one. */
export type Asked<T, Refusal> =
  { ok: true; value: T } | { ok: false; refusal: Refusal | undefined };

/** Gets `path`, or posts `body` to it, as whoever is signed in. */
export function askServer<T, Refusal>(path: string, body?: unknown): Promise<Asked<T, Refusal>> {
  if (body === undefined) return ask(path, {});
  const headers = { "content-type": "application/json" };
  return ask(path, { method: "POST", headers, body: JSON.stringify(body) });
}

/** Sends a file to `path`, as it is. */
export const sendFile = <T, Refusal>(method: "POST" | "PUT", path: string, file: Blob) =>
  ask<T, Refusal>(path, {
    method,
    headers: { "content-type": file.type || "application/octet-stream" },
    body: file,
  });

async function ask<T, Refusal>(path: string, init: RequestInit): Promise<Asked<T, Refusal>> {
  try {
    const response = await fetch(path, { credentials: "same-origin", ...init });
    const text = await response.text();
    const parsed: unknown = text ? JSON.parse(text) : null;
    if (response.ok) return { ok: true, value: parsed as T };
    return { ok: false, refusal: (parsed as Refusal | null) ?? undefined };
  } catch {
    // No connection, or something other than the server answered.
    return { ok: false, refusal: undefined };
  }
}
