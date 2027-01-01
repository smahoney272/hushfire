import type { Born } from "../room/generated/protocol";
import type {
  AccountRefused,
  AgeCorrected,
  AccountRoom,
  AccountView,
  DeletionStarted,
  DiscordStart,
  DiscordVerified,
  EmailSent,
  PasskeyChallenge,
  KudosCount,
  ProfileView,
  RecoveryCodes,
  SessionView,
  SignedIn,
  Ticket,
  Verified,
} from "./generated/protocol";

/** Why something didn't work: what the server said, or what the browser did. */
export type Refused =
  AccountRefused | "passkey-cancelled" | "passkey-unsupported" | "discord-cancelled";

/** What the server answered: what was asked for, or why not. */
export type Answer<T> =
  { ok: true; value: T } | { ok: false; reason: Refused; triesLeft: number | null };

/**
 * Asks the server something about accounts. The session travels in a cookie this script can't
 * read, so nothing here ever holds it.
 */
async function ask<T>(method: string, path: string, body?: unknown): Promise<Answer<T>> {
  try {
    const response = await fetch(path, {
      method,
      credentials: "same-origin",
      headers:
        body === undefined || body instanceof Blob ? {} : { "content-type": "application/json" },
      ...(body === undefined ? {} : { body: body instanceof Blob ? body : JSON.stringify(body) }),
    });
    const text = await response.text();
    const parsed: unknown = text ? JSON.parse(text) : null;
    if (response.ok) return { ok: true, value: parsed as T };
    const refusal = (parsed ?? {}) as { reason?: AccountRefused; tries_left?: number | null };
    return {
      ok: false,
      reason: refusal.reason ?? (response.status === 404 ? "not-offered" : "unavailable"),
      triesLeft: refusal.tries_left ?? null,
    };
  } catch {
    // No connection, or something other than the server answered.
    return { ok: false, reason: "unavailable", triesLeft: null };
  }
}

/** Sends a code to an address, to sign in or sign up. */
export const sendCode = (address: string) => ask<EmailSent>("POST", "/api/auth/email", { address });

/** Checks a code from an email. */
export const verifyCode = (challenge: string, code: string) =>
  ask<Verified>("POST", "/api/auth/email/verify", { challenge, code });

/** Makes an account for a confirmed address, with the age screen's answer. */
export const signUp = (signup: string, born: Born) =>
  ask<SignedIn>("POST", "/api/auth/signup", { signup, born });

/** Signs in with a recovery code. */
export const recover = (code: string) => ask<SignedIn>("POST", "/api/auth/recovery", { code });

/** Starts signing in with a passkey. */
export const startPasskeySignIn = () => ask<PasskeyChallenge>("POST", "/api/auth/passkey", {});

/** Signs in with the passkey the browser answered with. */
export const passkeySignIn = (ceremony: string, credential: unknown) =>
  ask<SignedIn>("POST", "/api/auth/passkey/verify", { ceremony, credential });

/** Starts making an account with a passkey, with the age screen's answer. */
export const startPasskeySignUp = (born: Born) =>
  ask<PasskeyChallenge>("POST", "/api/auth/passkey/signup", { born });

/** Makes the account with the passkey the browser made. */
export const passkeySignUp = (ceremony: string, credential: unknown, name: string) =>
  ask<SignedIn>("POST", "/api/auth/passkey/signup/verify", { ceremony, credential, name });

/** Starts adding a passkey to the account. */
export const startAddingPasskey = () =>
  ask<PasskeyChallenge>("POST", "/api/account/methods/passkey", {});

/** Adds the passkey the browser made to the account. */
export const addPasskey = (ceremony: string, credential: unknown, name: string) =>
  ask<AccountView>("POST", "/api/account/methods/passkey/verify", { ceremony, credential, name });

/** Where to send the browser to sign in with Discord. */
export const startDiscord = () => ask<DiscordStart>("POST", "/api/auth/discord", {});

/** Where to send the browser to add a Discord account to this one. */
export const startAddingDiscord = () =>
  ask<DiscordStart>("POST", "/api/account/methods/discord", {});

/** Finishes a Discord sign-in, with what Discord sent the browser back with. */
export const discordVerify = (code: string, state: string) =>
  ask<DiscordVerified>("POST", "/api/auth/discord/verify", { code, state });

/**
 * Reads what Discord sent the browser back with: a code and the state, or that the person said no.
 */
export function readDiscordReturn(
  search: string,
): { code: string; state: string } | { error: string } | undefined {
  const query = new URLSearchParams(search);
  const code = query.get("code");
  const state = query.get("state");
  if (code && state) return { code, state };
  const error = query.get("error");
  return error ? { error } : undefined;
}

/** Ends this session. */
export const signOut = () => ask<null>("POST", "/api/auth/sign-out", {});

/** The signed-in account. */
export const fetchAccount = () => ask<AccountView>("GET", "/api/account");

/** Everything kept about the account, to save as a file. Nothing here reads what's in it. */
export const fetchData = () => ask<unknown>("GET", "/api/account/data");

/** What the account was thanked for after games. */
export const fetchKudos = () => ask<KudosCount[]>("GET", "/api/account/kudos");

/** Changes what the account is called, its pronouns and its picture. */
export const changeProfile = (profile: ProfileView) =>
  ask<AccountView>("PUT", "/api/account/profile", profile);

/** Puts a photo on the account's profile, in place of any it had. */
export const uploadPhoto = (photo: Blob) => ask<AccountView>("PUT", "/api/account/photo", photo);

/** Deletes the account's photos, from the rooms it's in too. */
export const removePhoto = () => ask<AccountView>("DELETE", "/api/account/photo");

/** The rooms the account is in, the last used first. */
export const fetchAccountRooms = () => ask<AccountRoom[]>("GET", "/api/account/rooms");

/** Makes whoever has this device's key in a room the account's. The key goes on working. */
export const keepSeat = (room: string, key: string) =>
  ask<null>("POST", `/api/account/rooms/${encodeURIComponent(room)}`, { key });

/** A ticket that signs in one connection to a room. It works once, for 30 seconds. */
export const connectionTicket = () => ask<Ticket>("POST", "/api/auth/ticket", {});

/** Where the account is signed in. */
export const fetchSessions = () => ask<SessionView[]>("GET", "/api/account/sessions");

/** Ends one session. */
export const endSession = (id: string) =>
  ask<null>("DELETE", `/api/account/sessions/${encodeURIComponent(id)}`);

/** Ends every session but this one. */
export const endOtherSessions = () => ask<null>("POST", "/api/account/sessions/end-others", {});

/** Ten new recovery codes, replacing the old ones. */
export const newRecoveryCodes = () => ask<RecoveryCodes>("POST", "/api/account/recovery-codes", {});

/** Sends a code to an address, to add it to the account. */
export const sendAddCode = (address: string) =>
  ask<EmailSent>("POST", "/api/account/methods/email", { address });

/** Adds a confirmed address to the account. */
export const addEmail = (challenge: string, code: string) =>
  ask<AccountView>("POST", "/api/account/methods/email/verify", { challenge, code });

/** Removes a way in. */
export const removeMethod = (id: string) =>
  ask<AccountView>("DELETE", `/api/account/methods/${encodeURIComponent(id)}`);

/** Corrects the month and year of birth the account has. */
export const correctAge = (born: Born) => ask<AgeCorrected>("POST", "/api/account/age", born);

/** Corrects the country the account has, or keeps none. */
export const chooseCountry = (country: string | null) =>
  ask<AccountView>("POST", "/api/account/country", { country });

/** Starts deleting the account. */
export const deleteAccount = () => ask<DeletionStarted>("POST", "/api/account/deletion", {});

/**
 * Reads the secret an email's link carries in its fragment, `#<challenge>.<code>`. The fragment
 * never reaches any server.
 */
export function readLink(hash: string): { challenge: string; code: string } | undefined {
  const [, challenge, code] = /^#?([0-9a-f-]{36})\.([0-9A-Za-z-]{4,20})$/.exec(hash) ?? [];
  return challenge && code ? { challenge, code } : undefined;
}
