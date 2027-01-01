import type { Answer } from "./api";

/**
 * Passkeys in the browser (ADR 0026). The server sends WebAuthn options as JSON with binary values
 * in unpadded base64url, and takes the browser's answer back the same way. These turn one into the
 * other, since not every browser can yet.
 */

/** Whether this browser can make and use passkeys. */
export function passkeysWork(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.PublicKeyCredential === "function" &&
    typeof (navigator.credentials as CredentialsContainer | undefined)?.create === "function"
  );
}

function fromBase64url(text: string): ArrayBuffer {
  const base64 = text.replace(/-/g, "+").replace(/_/g, "/");
  const binary = atob(base64 + "=".repeat((4 - (base64.length % 4)) % 4));
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes.buffer;
}

function toBase64url(buffer: ArrayBuffer): string {
  let binary = "";
  for (const byte of new Uint8Array(buffer)) binary += String.fromCharCode(byte);
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

interface Descriptor {
  id: string;
  type: string;
  transports?: string[];
}

interface CreationJson {
  publicKey: Omit<
    PublicKeyCredentialCreationOptions,
    "challenge" | "user" | "excludeCredentials"
  > & {
    challenge: string;
    user: { id: string; name: string; displayName: string };
    excludeCredentials?: Descriptor[];
  };
}

interface RequestJson {
  publicKey: Omit<PublicKeyCredentialRequestOptions, "challenge" | "allowCredentials"> & {
    challenge: string;
    allowCredentials?: Descriptor[];
  };
}

const descriptor = (d: Descriptor): PublicKeyCredentialDescriptor => ({
  type: "public-key",
  id: fromBase64url(d.id),
  ...(d.transports ? { transports: d.transports as AuthenticatorTransport[] } : {}),
});

/** Why the browser didn't answer. */
function refusal(error: unknown): Answer<never> {
  const name = error instanceof DOMException ? error.name : "";
  return {
    ok: false,
    reason:
      name === "NotAllowedError" || name === "AbortError" || name === "InvalidStateError"
        ? "passkey-cancelled"
        : "passkey-unsupported",
    triesLeft: null,
  };
}

/** Asks the browser to make a passkey, with options from the server. */
export async function makePasskey(options: unknown): Promise<Answer<unknown>> {
  if (!passkeysWork()) return { ok: false, reason: "passkey-unsupported", triesLeft: null };
  const { challenge, user, excludeCredentials, ...rest } = (options as CreationJson).publicKey;
  try {
    const made = (await navigator.credentials.create({
      publicKey: {
        ...rest,
        challenge: fromBase64url(challenge),
        user: { ...user, id: fromBase64url(user.id) },
        ...(excludeCredentials ? { excludeCredentials: excludeCredentials.map(descriptor) } : {}),
      },
    })) as PublicKeyCredential | null;
    if (!made) return { ok: false, reason: "passkey-cancelled", triesLeft: null };
    const response = made.response as AuthenticatorAttestationResponse;
    return {
      ok: true,
      value: {
        id: made.id,
        rawId: toBase64url(made.rawId),
        type: made.type,
        response: {
          attestationObject: toBase64url(response.attestationObject),
          clientDataJSON: toBase64url(response.clientDataJSON),
          // Not every browser can say how the passkey is reached.
          transports:
            (response as Partial<AuthenticatorAttestationResponse>).getTransports?.() ?? [],
        },
        extensions: made.getClientExtensionResults(),
      },
    };
  } catch (error) {
    return refusal(error);
  }
}

/** Asks the browser to sign in with one of its passkeys for this site, with options from the server. */
export async function answerWithPasskey(options: unknown): Promise<Answer<unknown>> {
  if (!passkeysWork()) return { ok: false, reason: "passkey-unsupported", triesLeft: null };
  const { challenge, allowCredentials, ...rest } = (options as RequestJson).publicKey;
  try {
    const used = (await navigator.credentials.get({
      publicKey: {
        ...rest,
        challenge: fromBase64url(challenge),
        ...(allowCredentials ? { allowCredentials: allowCredentials.map(descriptor) } : {}),
      },
    })) as PublicKeyCredential | null;
    if (!used) return { ok: false, reason: "passkey-cancelled", triesLeft: null };
    const response = used.response as AuthenticatorAssertionResponse;
    return {
      ok: true,
      value: {
        id: used.id,
        rawId: toBase64url(used.rawId),
        type: used.type,
        response: {
          authenticatorData: toBase64url(response.authenticatorData),
          clientDataJSON: toBase64url(response.clientDataJSON),
          signature: toBase64url(response.signature),
          userHandle: response.userHandle ? toBase64url(response.userHandle) : null,
        },
        extensions: used.getClientExtensionResults(),
      },
    };
  } catch (error) {
    return refusal(error);
  }
}
