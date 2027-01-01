import type { Night } from "@hushfire/engine";
import { useEffect, useRef } from "react";
import { useNightSettings } from "../settings/SettingsProvider";

/** How long a buzz is, in milliseconds. */
const BUZZ = 200;

/**
 * A phone at a real table goes dark for the night and buzzes as each part of it starts. It goes only by
 * what the whole table is told, never by what its own player is asked, so every phone does the same at
 * the same moment and none gives its player away.
 */
export function useNightPhone(atTable: boolean, night: Night | undefined) {
  const { dim, buzz, darken } = useNightSettings();
  const dark = atTable && dim && night !== undefined;
  useEffect(() => {
    darken(dark);
    return () => darken(false);
  }, [dark, darken]);

  const now = atTable && night ? `${night.number}-${night.slot}-${night.planning}` : "";
  const before = useRef(now);
  useEffect(() => {
    if (before.current === now) return;
    before.current = now;
    if (now !== "" && buzz && "vibrate" in navigator) navigator.vibrate(BUZZ);
  }, [now, buzz]);
}
