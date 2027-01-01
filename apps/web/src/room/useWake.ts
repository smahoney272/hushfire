import type { Night } from "@hushfire/engine";
import { useLayoutEffect, useRef } from "react";
import { useMoment } from "../settings/useMoment";

/**
 * What's asked opens like an eye as the night moves on. It goes only by what the whole table is told, never by what
 * its own player is asked, so every screen does it at the same moment, whether or not its player is awake.
 */
export function useWake(night: Night | undefined) {
  const screen = useRef<HTMLElement>(null);
  const play = useMoment();
  const number = night?.number;
  const now = night && `${night.slot}-${night.planning}`;
  const before = useRef({ number, now });
  useLayoutEffect(() => {
    const was = before.current;
    before.current = { number, now };
    // The start of a night has a moment of its own.
    if (now === undefined || was.number !== number || was.now === now) return undefined;
    return play((move) =>
      move(
        screen.current,
        {
          clipPath: [
            "ellipse(0% 0% at 50% 50%)",
            "ellipse(62% 5% at 50% 50%)",
            "ellipse(64% 3% at 50% 50%)",
            "ellipse(110% 90% at 50% 50%)",
          ],
        },
        { duration: 900, easing: "ease-in-out" },
      ),
    );
  }, [number, now, play]);
  return screen;
}
