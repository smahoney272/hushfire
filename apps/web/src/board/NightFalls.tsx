import type { Night } from "@hushfire/engine";
import { Mark } from "@hushfire/ui";
import { useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useMoment } from "../settings/useMoment";
import "./moments.css";

/** The number of a night that has just begun, until its moment is over. */
function useNewNight(ready: boolean, night: Night | undefined) {
  const [seen, setSeen] = useState<{ number: number | undefined }>();
  const [falling, setFalling] = useState<number>();
  const number = night?.number;
  if (ready && (!seen || seen.number !== number)) {
    setSeen({ number });
    // Someone who comes back in the middle of a night isn't shown it falling.
    setFalling(seen ? number : undefined);
  }
  return { falling, done: () => setFalling(undefined) };
}

interface NightFallsProps {
  /** Whether it's known what's happening at the table yet. */
  ready: boolean;
  night: Night | undefined;
}

/**
 * Night falls: the firelight is drawn in from the edges until only an ember is left. It goes only by what the whole table is told,
 * so every screen does the same. The screen is already the night's underneath, and says so in words.
 */
export function NightFalls({ ready, night }: NightFallsProps) {
  const { falling, done } = useNewNight(ready, night);
  return falling === undefined ? null : <Falling key={falling} onDone={done} />;
}

function Falling({ onDone }: { onDone: () => void }) {
  const { t } = useTranslation();
  const cover = useRef<HTMLDivElement>(null);
  const play = useMoment();
  const done = useRef(onDone);
  useLayoutEffect(() => {
    done.current = onDone;
  });
  useLayoutEffect(
    () =>
      play(
        (move) => {
          const within = (name: string) => cover.current?.querySelector(name);
          move(
            cover.current,
            { "--light": ["112%", "24%", "0%"] },
            { duration: 1900, easing: "ease-in-out" },
            null,
          );
          move(
            within(".night-falls__fire"),
            { transform: ["scale(1.6)", "scale(1.8, 1.4)", "scale(1)"] },
            { duration: 1700, easing: "ease-in" },
            null,
          );
          move(
            within(".night-falls__words"),
            { opacity: [0, 1], transform: ["translateY(14px)", "none"] },
            { duration: 600, delay: 1200, easing: "cubic-bezier(0.2, 0.8, 0.2, 1)" },
            null,
          );
          // It comes over the screen, and leaves the night's own once it's dark.
          move(
            cover.current,
            { opacity: [0, 1, 1, 0], offset: [0, 0.08, 0.84, 1] },
            { duration: 3000, fill: "both" },
            { opacity: [0, 1, 1, 0] },
            1600,
          );
        },
        () => done.current(),
      ),
    [play],
  );
  return (
    <div ref={cover} className="night-falls" aria-hidden="true">
      <span className="night-falls__fire">
        <Mark size={56} />
      </span>
      <p className="hf-moment night-falls__words">{t("board.game.nightFalls")}</p>
    </div>
  );
}
