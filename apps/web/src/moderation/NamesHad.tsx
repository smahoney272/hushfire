import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useWhen } from "../shared/useWhen";
import { openNames } from "./api";
import type { PastName } from "./generated/protocol";
import { ReasonForm } from "./ReasonForm";

/** Opening the names whoever a case is about goes by, and those they did, once there's a reason to. */
export function NamesHad({ id }: { id: string }) {
  const { t } = useTranslation();
  const when = useWhen();
  const [names, setNames] = useState<PastName[]>();
  const shown = useRef<HTMLDivElement>(null);
  // The button they pressed is gone.
  useEffect(() => {
    if (names) shown.current?.focus();
  }, [names]);
  return (
    <details className="board__more">
      <summary>{t("moderation.names.title")}</summary>
      {names ? (
        <div ref={shown} tabIndex={-1}>
          {names.length === 0 ? <p>{t("moderation.names.none")}</p> : null}
          <ul className="moderation__list">
            {names.map(({ name, place, until }, at) => (
              <li key={at}>
                <strong>{name}</strong>
                {place === null ? "" : ` · ${place}`}
                {" · "}
                {until === null
                  ? t("moderation.names.now")
                  : t("moderation.names.until", { when: when(until) })}
              </li>
            ))}
          </ul>
        </div>
      ) : (
        <ReasonForm
          label={t("moderation.names.reason")}
          help={t("moderation.names.help")}
          go={t("moderation.names.go")}
          send={async (reason) => {
            const answer = await openNames(id, reason);
            if (!answer.ok) return answer.reason;
            setNames(answer.value.names);
            return undefined;
          }}
        />
      )}
    </details>
  );
}
