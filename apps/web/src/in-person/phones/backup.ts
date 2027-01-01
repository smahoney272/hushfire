/**
 * The backup code of an in-person game whose players use their phones, and the encryption of its
 * backups (ADR 0037). The server keeps the backup but can't read it: the key comes from the code,
 * which only the board shows.
 *
 * A code is 128 random bits, written as 26 letters and digits in groups of four, from an alphabet
 * without look-alikes (Crockford's base 32). HKDF gives two things from it: an AES-GCM key for the
 * backup, and a proof that lets whoever has the code restore the game. The server keeps only the
 * proof's SHA-256.
 */

/** Crockford's base 32: no I, L, O or U. */
const alphabet = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/** How many random bytes a code holds. */
const size = 16;

/** Makes a new backup code. */
export function newCode(): string {
  return format(crypto.getRandomValues(new Uint8Array(size)));
}

/** Writes a code's bytes as it's shown: groups of four, joined by dashes. */
function format(bytes: Uint8Array): string {
  let bits = 0;
  let value = 0;
  let text = "";
  for (const byte of bytes) {
    value = (value << 8) | byte;
    bits += 8;
    while (bits >= 5) {
      bits -= 5;
      text += alphabet.charAt((value >> bits) & 31);
    }
  }
  if (bits > 0) text += alphabet.charAt((value << (5 - bits)) & 31);
  return text.match(/.{1,4}/g)?.join("-") ?? text;
}

/**
 * Reads a code as someone typed it, or `undefined` if it isn't one. Case, spaces and dashes
 * don't matter, and the letters people mistake for digits count as those digits.
 */
export function readCode(typed: string): Uint8Array<ArrayBuffer> | undefined {
  const text = typed.toUpperCase().replace(/[\s-]/g, "").replace(/[IL]/g, "1").replace(/O/g, "0");
  if (text.length !== Math.ceil((size * 8) / 5)) return undefined;
  const bytes = new Uint8Array(size);
  let bits = 0;
  let value = 0;
  let at = 0;
  for (const char of text) {
    const digit = alphabet.indexOf(char);
    if (digit < 0) return undefined;
    value = ((value << 5) | digit) & 0xffff;
    bits += 5;
    if (bits >= 8) {
      bits -= 8;
      if (at < size) bytes[at] = (value >> bits) & 0xff;
      at += 1;
    }
  }
  return bytes;
}

/** A typed code as it's shown, or `undefined` if it isn't one. */
export function tidyCode(typed: string): string | undefined {
  const bytes = readCode(typed);
  return bytes && format(bytes);
}

/** What a code gives: the key for its backups, and the proof that restores the game. */
export interface Keys {
  key: CryptoKey;
  /** 32 bytes in lowercase hexadecimal, as the server takes it. */
  proof: string;
}

const encoder = new TextEncoder();

/** Works out the key and the proof from a code, or `undefined` if it isn't one. */
export async function keysOf(code: string): Promise<Keys | undefined> {
  const bytes = readCode(code);
  if (!bytes) return undefined;
  const root = await crypto.subtle.importKey("raw", bytes, "HKDF", false, [
    "deriveKey",
    "deriveBits",
  ]);
  const hkdf = (info: string) => ({
    name: "HKDF",
    hash: "SHA-256",
    salt: new Uint8Array(0),
    info: encoder.encode(info),
  });
  const key = await crypto.subtle.deriveKey(
    hkdf("hushfire in-person backup key"),
    root,
    { name: "AES-GCM", length: 256 },
    false,
    ["encrypt", "decrypt"],
  );
  const bits = await crypto.subtle.deriveBits(hkdf("hushfire in-person restore proof"), root, 256);
  const proof = [...new Uint8Array(bits)].map((b) => b.toString(16).padStart(2, "0")).join("");
  return { key, proof };
}

/** How long AES-GCM's nonce is, in bytes. */
const nonce = 12;

/** Encrypts a backup: a fresh nonce, then the ciphertext with its tag. */
export async function seal(key: CryptoKey, text: string): Promise<Uint8Array<ArrayBuffer>> {
  const iv = crypto.getRandomValues(new Uint8Array(nonce));
  const sealed = await crypto.subtle.encrypt({ name: "AES-GCM", iv }, key, encoder.encode(text));
  const out = new Uint8Array(nonce + sealed.byteLength);
  out.set(iv);
  out.set(new Uint8Array(sealed), nonce);
  return out;
}

/** Decrypts a backup, or `undefined` if this key didn't seal it or it was changed. */
export async function open(
  key: CryptoKey,
  sealed: Uint8Array<ArrayBuffer>,
): Promise<string | undefined> {
  if (sealed.length <= nonce) return undefined;
  try {
    const iv = sealed.slice(0, nonce);
    const plain = await crypto.subtle.decrypt({ name: "AES-GCM", iv }, key, sealed.slice(nonce));
    return new TextDecoder().decode(plain);
  } catch {
    return undefined;
  }
}
