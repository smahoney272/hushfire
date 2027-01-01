import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { fetchUpdate } from "./api";
import type { UpdateCheck } from "./generated/protocol";

/** Whether there's a newer release. It comes after the rest, because the server asks another site. */
export function UpdatePart() {
  const { t } = useTranslation();
  const [found, setFound] = useState<UpdateCheck>({ state: "off" });
  useEffect(() => {
    let live = true;
    void fetchUpdate().then((answer) => {
      if (live && answer.ok) setFound(answer.value);
    });
    return () => {
      live = false;
    };
  }, []);

  return (
    <div role="status">
      {found.state === "off" ? null : found.state === "newer" ? (
        <p className={found.security ? "board__problem" : undefined}>
          {t(found.security ? "console.update.security" : "console.update.newer", {
            version: found.version,
          })}{" "}
          {found.notes === null ? null : (
            <a href={found.notes} target="_blank" rel="noopener noreferrer">
              {t("console.update.notes")}
            </a>
          )}
        </p>
      ) : (
        <p className="hf-small board__muted">
          {t(found.state === "current" ? "console.update.current" : "console.update.unknown")}
        </p>
      )}
    </div>
  );
}
