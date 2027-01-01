import { useEffect, useState } from "react";
import type { HeldKey } from "./choices";

/** Whether someone types where they are, so a key they press isn't for talking. */
const isTyping = (target: EventTarget | null) =>
  target instanceof Element &&
  target.closest("input, textarea, select, [contenteditable]") !== null;

/**
 * Whether someone is holding their key or button to talk. `on` while they're in voice and have chosen to. Leaving the
 * page lets go, since it's never told that they did.
 */
export function useHolding(on: boolean, key: HeldKey | undefined) {
  const [holding, setHolding] = useState(false);
  const code = key?.code;
  useEffect(() => {
    if (!on) return;
    const letGo = () => setHolding(false);
    const down = (event: KeyboardEvent) => {
      const { ctrlKey, altKey, metaKey, target } = event;
      if (event.code !== code || ctrlKey || altKey || metaKey || isTyping(target)) return;
      event.preventDefault();
      setHolding(true);
    };
    const up = (event: KeyboardEvent) => {
      if (event.code === code) letGo();
    };
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    window.addEventListener("blur", letGo);
    document.addEventListener("visibilitychange", letGo);
    return () => {
      letGo();
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
      window.removeEventListener("blur", letGo);
      document.removeEventListener("visibilitychange", letGo);
    };
  }, [code, on]);
  return [holding, setHolding] as const;
}
