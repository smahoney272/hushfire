import type { Night } from "@hushfire/engine";
import { Button } from "@hushfire/ui";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Wording } from "../game/wording";

/** What the table is told of the night, as far as calling it goes. */
interface Moment {
  /** Which part of which night, or nothing by day. */
  key: string;
  /** The roles it's for. Empty while everyone sleeps. */
  roles: readonly string[];
}

const momentOf = (night: Night | undefined): Moment => ({
  key: night ? `${night.number}-${night.slot}-${night.planning}` : "",
  roles: night && !night.planning ? night.roles : [],
});

interface NightCallsProps {
  /** The night as the whole table is told of it, so that a call can't give anything away. */
  night: Night | undefined;
  wording: Wording;
  /** Whether each call is read out loud as it comes. */
  aloud: boolean;
}

/**
 * What to say to a room with its eyes closed, for the Narrator to read, or for this device to say. It names the
 * roles being called and never the players.
 */
export function NightCalls({ night, wording, aloud }: NightCallsProps) {
  const { t, i18n } = useTranslation();
  const now = momentOf(night);
  const [{ at, before }, setMoments] = useState<{ at: Moment; before: Moment }>({
    at: now,
    // Whoever was called before this opened is not known, so nobody is told to close their eyes.
    before: { ...now, roles: [] },
  });
  if (at.key !== now.key) setMoments({ at: now, before: at });

  const names = (roles: readonly string[]) =>
    wording.list(roles.map((role) => wording.name("role", role)));
  const call = [
    before.roles.length > 0 && t("board.calls.close", { roles: names(before.roles) }),
    at.key === "" && before.key !== "" && t("board.calls.morning"),
    at.key !== "" && before.key === "" && t("board.calls.night"),
    at.roles.length > 0 && t("board.calls.open", { roles: names(at.roles) }),
  ]
    .filter(Boolean)
    .join(" ");

  const speak = useRef(aloud);
  useEffect(() => {
    speak.current = aloud;
  }, [aloud]);
  const changed = at.key !== before.key;
  useEffect(() => {
    if (changed && speak.current) say(call, i18n.language);
  }, [changed, call, at.key, i18n.language]);

  // By day there's only the call that ended the night, which was said already.
  if (call === "" || at.key === "") return null;
  return (
    <div className="board__call">
      <p className="hf-label">{t("board.calls.title")}</p>
      <p className="hf-body-lg">{t("board.calls.quote", { call })}</p>
      {canSpeak() ? (
        <Button onClick={() => say(call, i18n.language)}>{t("board.calls.say")}</Button>
      ) : null}
    </div>
  );
}

const canSpeak = () => "speechSynthesis" in window;

/** Says something out loud, instead of whatever is still being said. */
function say(words: string, language: string) {
  if (!canSpeak()) return;
  const spoken = new SpeechSynthesisUtterance(words);
  spoken.lang = language;
  window.speechSynthesis.cancel();
  window.speechSynthesis.speak(spoken);
}
