import { useCallback } from "react";
import { useMotionLevel } from "./SettingsProvider";

/** Moves one thing. With less motion it does `calm` instead, a fade unless told otherwise, or stays still. */
export type Move = (
  element: Element | null | undefined,
  frames: PropertyIndexedKeyframes,
  timing: KeyframeAnimationOptions,
  calm?: PropertyIndexedKeyframes | null,
  /** How long it takes in Calm, in milliseconds. */
  calmly?: number,
) => void;

/** How long a fade takes in Calm, in milliseconds. */
const FADE = 300;
/** The longest a fade waits for whatever it follows. */
const FADE_WAIT = 200;

/**
 * Plays one of the few big moments (docs/design/mockups/motion). Everything on the page is already where it ends
 * up, and moves there from where it was, so any press skips to the end and nothing waits for the picture. `after`
 * runs once it's over, at once if nothing moved. Gives back a way to stop it early, without `after`.
 */
export function useMoment() {
  const level = useMotionLevel();
  return useCallback(
    (scene: (move: Move) => void, after?: () => void): (() => void) => {
      const running: Animation[] = [];
      scene((element, frames, timing, calm = { opacity: [0, 1] }, calmly = FADE) => {
        if (!element || !("animate" in element) || level === "off") return;
        if (level === "full") {
          running.push(element.animate(frames, { fill: "backwards", ...timing }));
        } else if (calm) {
          const delay = Math.min(timing.delay ?? 0, FADE_WAIT);
          running.push(element.animate(calm, { fill: "backwards", duration: calmly, delay }));
        }
      });
      if (running.length === 0) {
        after?.();
        return () => undefined;
      }
      const skip = () => running.forEach((animation) => animation.finish());
      const heard = ["pointerdown", "keydown"] as const;
      for (const press of heard) document.addEventListener(press, skip);
      const quiet = () => {
        for (const press of heard) document.removeEventListener(press, skip);
      };
      let stopped = false;
      const over = () => {
        if (stopped) return;
        quiet();
        after?.();
      };
      // A cancelled animation never finishes, which it says by failing.
      void Promise.all(running.map(({ finished }) => finished)).then(over, () => undefined);
      return () => {
        stopped = true;
        quiet();
        for (const animation of running) animation.cancel();
      };
    },
    [level],
  );
}
