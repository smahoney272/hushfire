import { useTranslation } from "react-i18next";
import { useWhen } from "../shared/useWhen";
import type { DirectEvidence } from "./evidence";

/** A reported direct message among those round it, with what was taken back. */
export function DirectShown({ direct }: DirectEvidence) {
  const { t } = useTranslation();
  const when = useWhen();
  const { message, reported, reporter, for_space: place, messages } = direct;
  return (
    <>
      <p>
        {place === undefined
          ? t("moderation.evidence.direct", { reported, reporter })
          : t("moderation.evidence.directTeam", { reported, reporter, place })}
      </p>
      <ol className="moderation__chat">
        {messages.map(({ id, by_reporter, words, taken_back, at }) => (
          <li key={id}>
            <p className="hf-small">
              {id === message ? <strong>{t("moderation.evidence.reportedMessage")} </strong> : null}
              {by_reporter ? reporter : reported} <span className="board__muted">{when(at)}</span>
            </p>
            <p className="moderation__said">
              {taken_back ? t("moderation.evidence.takenBack", { words }) : words}
            </p>
          </li>
        ))}
      </ol>
    </>
  );
}
