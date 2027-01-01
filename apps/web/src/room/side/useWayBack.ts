import { useEffect, useRef } from "react";

/**
 * Goes back to the square with Alt and Q, from anywhere on the page and while typing too, since people type where they
 * talk. It goes by where the key is, as Alt writes another letter on some keyboards. `back` is undefined for someone
 * who's in the square.
 */
export function useWayBack(back: (() => void) | undefined) {
  const last = useRef(back);
  useEffect(() => {
    last.current = back;
  });
  const on = back !== undefined;
  useEffect(() => {
    if (!on) return;
    const down = (event: KeyboardEvent) => {
      const { code, altKey, ctrlKey, metaKey, shiftKey, repeat } = event;
      if (code !== "KeyQ" || !altKey || ctrlKey || metaKey || shiftKey || repeat) return;
      event.preventDefault();
      last.current?.();
    };
    window.addEventListener("keydown", down);
    return () => window.removeEventListener("keydown", down);
  }, [on]);
}
