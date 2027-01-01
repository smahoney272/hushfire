import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import type { Said, Talk } from "./evidence";

interface VoiceShownProps {
  voice: Talk[];
}

function useTime() {
  const { i18n } = useTranslation();
  return useMemo(
    () => new Intl.DateTimeFormat(i18n.language, { timeStyle: "medium" }),
    [i18n.language],
  );
}

/** Captions the reporter was sent, and chose to show. */
export function CaptionsShown({ captions }: { captions: Said[] }) {
  const { t } = useTranslation();
  const time = useTime();
  return (
    <>
      <h3 className="hf-subheading">{t("moderation.evidence.captions")}</h3>
      <p>{t("moderation.evidence.captionsHelp")}</p>
      <ol className="moderation__chat">
        {captions.map(({ person, name, at, words, private: aside }, n) => (
          <li key={`${person}-${at}-${n}`}>
            <strong>{name ?? t("moderation.evidence.gone")}</strong>{" "}
            {time.format(new Date(at * 1000))}
            {aside ? ` ${t("moderation.evidence.inPrivate")}` : null}: {words}
          </li>
        ))}
      </ol>
    </>
  );
}

/** Whom a reporter's app heard talking, and when. What they said isn't kept anywhere. */
export function VoiceShown({ voice }: VoiceShownProps) {
  const { t } = useTranslation();
  const time = useTime();
  return (
    <>
      <h3 className="hf-subheading">{t("moderation.evidence.voice")}</h3>
      <p>{t("moderation.evidence.voiceHelp")}</p>
      <ol className="moderation__chat">
        {voice.map(({ person, name, from, to, private: aside }, n) => (
          <li key={`${person}-${from}-${n}`}>
            <strong>{name ?? t("moderation.evidence.gone")}</strong>{" "}
            {t("moderation.evidence.talked", {
              when: time.format(new Date(from * 1000)),
              count: Math.max(1, to - from),
            })}
            {aside ? ` ${t("moderation.evidence.inPrivate")}` : null}
          </li>
        ))}
      </ol>
    </>
  );
}
