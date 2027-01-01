import { useEffect, useRef } from "react";
import { now, type Clock } from "../board/Countdown";
import { useTimeWarning } from "../settings/SettingsProvider";

/** When to warn, in seconds before a timer ends, and how many times it beeps and buzzes. */
const warnings = [
  { at: 60, times: 1 },
  { at: 10, times: 2 },
];
/** How long a beep or a buzz is and how long is left after it, in seconds. */
const [LONG, GAP] = [0.12, 0.1];

/** Beeps softly. It does nothing where the browser won't play a sound yet. */
function beep(times: number) {
  if (!("AudioContext" in window)) return;
  const sound = new AudioContext();
  const starts = sound.currentTime + 0.02;
  let last: OscillatorNode | undefined;
  for (let n = 0; n < times; n += 1) {
    const [from, note, volume] = [
      starts + n * (LONG + GAP),
      sound.createOscillator(),
      sound.createGain(),
    ];
    note.frequency.value = 660;
    volume.gain.setValueAtTime(0, from);
    volume.gain.linearRampToValueAtTime(0.12, from + 0.02);
    volume.gain.linearRampToValueAtTime(0, from + LONG);
    note.connect(volume).connect(sound.destination);
    note.start(from);
    note.stop(from + LONG);
    last = note;
  }
  last?.addEventListener("ended", () => void sound.close());
}

/**
 * Warns that a timer is about to end, by sound or by buzzing, as this device's settings say. Everyone's timer is the
 * same, so it tells nobody nearby anything about who hears it.
 */
export function useTimeWarnings(timer: Clock | undefined) {
  const how = useTimeWarning();
  const endsAt = timer?.endsAt ?? undefined;
  const hows = useRef(how);
  // The end that each was last given for. The server's clock can move that by a second when it's told again.
  const given = useRef(new Map<number, number>());
  useEffect(() => {
    hows.current = how;
  }, [how]);
  useEffect(() => {
    if (endsAt === undefined) return undefined;
    const waits = warnings
      .map(({ at, times }) => ({ times, wait: endsAt - at - now() }))
      // A browser can't wait for more than 24 days.
      .filter(({ wait }) => wait > 0 && wait * 1000 < 2 ** 31)
      .map(({ times, wait }) =>
        setTimeout(() => {
          if (Math.abs((given.current.get(times) ?? 0) - endsAt) < 5) return;
          given.current.set(times, endsAt);
          const chosen = hows.current;
          if (chosen === "both" || chosen === "sound") beep(times);
          if ((chosen === "both" || chosen === "buzz") && "vibrate" in navigator) {
            navigator.vibrate(
              Array.from({ length: times * 2 - 1 }, (_, n) => (n % 2 ? GAP : LONG) * 1000),
            );
          }
        }, wait * 1000),
      );
    return () => {
      for (const wait of waits) clearTimeout(wait);
    };
  }, [endsAt]);
}
