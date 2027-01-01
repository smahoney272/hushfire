import type { KeptSetup } from "./generated/protocol";

/** Where this device keeps setups. */
export const setupsKey = "hushfire.setups.v1";
/** The most it keeps, which is as many as an account does. */
const most = 50;

const isSetup = (value: unknown): value is KeptSetup => {
  const { name, game, modifiers, changes } = (value ?? {}) as Partial<
    Record<keyof KeptSetup, unknown>
  >;
  return (
    typeof name === "string" &&
    typeof game === "string" &&
    Array.isArray(modifiers) &&
    typeof changes === "object" &&
    changes !== null
  );
};

/** The setups kept on this device, by name. Anything that can't be read is left out. */
export function onDevice(): KeptSetup[] {
  try {
    const found: unknown = JSON.parse(localStorage.getItem(setupsKey) ?? "[]");
    return Array.isArray(found) ? found.filter(isSetup) : [];
  } catch {
    return [];
  }
}

function write(setups: KeptSetup[]): boolean {
  try {
    localStorage.setItem(setupsKey, JSON.stringify(setups));
    return true;
  } catch {
    // There's no room, or the browser doesn't let pages keep anything.
    return false;
  }
}

/** Keeps one, in place of any with the same name. Returns why not, if it wasn't kept. */
export function keepOnDevice(setup: KeptSetup): "too-many-setups" | "no-room" | undefined {
  const others = onDevice().filter(({ name }) => name !== setup.name);
  if (others.length >= most) return "too-many-setups";
  const all = [...others, setup].sort((a, b) => a.name.localeCompare(b.name));
  return write(all) ? undefined : "no-room";
}

export const forgetOnDevice = (gone: string) =>
  write(onDevice().filter(({ name }) => name !== gone));
