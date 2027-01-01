import { useEffect, useRef, type RefObject } from "react";

/**
 * Moves the focus to the heading when a screen's step changes without anyone going anywhere, so
 * keyboard and screen-reader users start the new step from its top. The first step is left alone.
 */
export function useStepFocus<T extends HTMLElement>(step: string): RefObject<T | null> {
  const screen = useRef<T>(null);
  const before = useRef(step);
  useEffect(() => {
    if (before.current === step) return;
    before.current = step;
    const heading = screen.current?.querySelector("h1");
    if (!heading) return;
    heading.setAttribute("tabindex", "-1");
    heading.focus();
  }, [step]);
  return screen;
}
