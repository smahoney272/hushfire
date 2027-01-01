import type { DeadlineId } from "@hushfire/engine";
import { useAnnounce } from "@hushfire/ui";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import type { TimeTelling } from "../settings/settings";
import { useTimeTelling } from "../settings/SettingsProvider";
import { clockIn, longIn } from "../shared/formats";
import { useWhen } from "../shared/useWhen";

/** The time now, in whole seconds since 1970. */
export const now = () => Math.floor(Date.now() / 1000);

/** A timer, by this device's clock. */
export interface Clock {
  id: DeadlineId;
  /** Seconds left when it last started or stopped. `undefined` if it's paused and nobody said. */
  left: number | undefined;
  /** When it ends. `null` while it's paused. */
  endsAt: number | null;
}

/** From this many seconds, a timer is a long one: it shows the day and time it ends, and how long that is in words. */
export const LONG = 3600;

const early = (left: number) => left === LONG || left === 24 * LONG;

/** When the time left is announced, in seconds (ADR 0005: a warning before anything happens). */
const told: Record<TimeTelling, (left: number) => boolean> = {
  never: () => false,
  warnings: (left) => left === 60 || left === 10 || early(left),
  often: (left) => (left > LONG ? left % LONG === 0 : left % 60 === 0 || left === 30 || left <= 10),
};

interface CountdownProps {
  timer: Clock;
  /** What the timer is for, such as a countdown to point. "Time left" if not given. */
  label?: string | undefined;
  /** Called when it runs out, where this device keeps the time. */
  onEnd?: ((id: DeadlineId) => void) | undefined;
}

/**
 * The time left, as numbers and as a bar that empties. It says when a minute and ten seconds are
 * left, and a day and an hour of a long one, or as often as the listener chose. The bar moves smoothly only at full motion: calm and off move it once a second, with no
 * movement in between, by the motion levels in the shared styles.
 */
export function Countdown({ timer, onEnd, label }: CountdownProps) {
  const { t, i18n } = useTranslation();
  const announce = useAnnounce();
  const telling = useTimeTelling();
  const when = useWhen();
  const { id, endsAt } = timer;
  const [time, setTime] = useState(now);
  const left =
    endsAt === null ? timer.left : Math.max(0, Math.min(timer.left ?? Infinity, endsAt - time));

  useEffect(() => {
    if (endsAt === null) return undefined;
    const tick = setInterval(() => setTime(now()), 250);
    return () => clearInterval(tick);
  }, [endsAt]);

  const before = useRef(left);
  useEffect(() => {
    const last = before.current;
    before.current = left;
    if (left === undefined || last === undefined) return;
    // A tick can come late and miss a second.
    const passed = Array.from({ length: Math.max(0, last - left) }, (_, i) => left + i);
    if (left === 0 || !passed.some(told[telling])) return;
    announce(
      left >= LONG
        ? t("board.timer.warningLong", { long: longIn(i18n.language, left) })
        : t("board.timer.warning", { count: left }),
    );
  }, [announce, i18n.language, left, t, telling]);

  // Runs out once for each time it's set, whatever the game does about it.
  const ended = useRef<number>(undefined);
  useEffect(() => {
    if (endsAt === null || left !== 0 || ended.current === endsAt) return;
    ended.current = endsAt;
    onEnd?.(id);
  }, [endsAt, id, left, onEnd]);

  const whole = timer.left;
  const long = left !== undefined && left >= LONG;
  const share = left === undefined || !whole ? undefined : Math.min(1, left / whole);
  return (
    <p className="board__timer">
      <span className="hf-small">
        {label ?? t("board.timer.left")}
        {endsAt === null ? ` (${t("board.timer.paused")})` : null}
      </span>{" "}
      {left === undefined ? null : (
        <span className="hf-timer" role="timer">
          {long ? longIn(i18n.language, left) : clockIn(i18n.language, left)}
        </span>
      )}
      {long && endsAt !== null ? (
        <span className="hf-small board__timer-when">
          {t("board.timer.ends", { when: when(endsAt) })}
        </span>
      ) : null}
      {share === undefined ? null : (
        // The numbers say the same, so the bar is for eyes only.
        <span className="board__timer-bar" aria-hidden="true" data-paused={endsAt === null}>
          <span style={{ inlineSize: `${share * 100}%` }} />
        </span>
      )}
    </p>
  );
}
