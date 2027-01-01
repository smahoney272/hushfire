import { describe, expect, test } from "vitest";
import { keysOf, newCode, open, readCode, seal, tidyCode } from "./backup";

describe("backup codes", () => {
  test("a new code is 26 characters in groups of four, without look-alikes", () => {
    const code = newCode();
    expect(code).toMatch(/^([0-9A-HJKMNP-TV-Z]{4}-){6}[0-9A-HJKMNP-TV-Z]{2}$/);
    expect(newCode()).not.toBe(code);
  });

  test("a code reads back however it's typed", () => {
    const code = newCode();
    const bytes = readCode(code);
    expect(bytes).toHaveLength(16);
    const typed = ` ${code.toLowerCase().replaceAll("-", " ").replaceAll("0", "o")} `;
    expect(readCode(typed)).toEqual(bytes);
    expect(tidyCode(typed)).toBe(code);
    expect(readCode(code.slice(1))).toBeUndefined();
    expect(readCode(`${code.slice(0, -1)}U`)).toBeUndefined();
  });

  test("a code's backup opens only with the same code, and gives the same proof", async () => {
    const code = newCode();
    const keys = await keysOf(code);
    if (!keys) throw new Error("no keys");
    expect(keys.proof).toMatch(/^[0-9a-f]{64}$/);
    const again = await keysOf(code.toLowerCase());
    expect(again?.proof).toBe(keys.proof);

    const sealed = await seal(keys.key, '{"board":"secret"}');
    expect(new TextDecoder().decode(sealed)).not.toContain("secret");
    expect(await open(keys.key, sealed)).toBe('{"board":"secret"}');
    if (!again) throw new Error("no keys");
    expect(await open(again.key, sealed)).toBe('{"board":"secret"}');

    const other = await keysOf(newCode());
    if (!other) throw new Error("no keys");
    expect(other.proof).not.toBe(keys.proof);
    expect(await open(other.key, sealed)).toBeUndefined();
    const changed = sealed.slice();
    changed[changed.length - 1] = (changed.at(-1) ?? 0) ^ 1;
    expect(await open(keys.key, changed)).toBeUndefined();
    expect(await keysOf("not a code")).toBeUndefined();
  });
});
