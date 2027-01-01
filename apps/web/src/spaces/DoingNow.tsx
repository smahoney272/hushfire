import { useTranslation } from "react-i18next";
import { useList } from "../shared/formats";
import type { Doing } from "./generated/protocol";

/** What someone lets this person see of them, if there's anything (ADR 0136). */
export function DoingNow({ in_game, in_common }: Doing) {
  const { t } = useTranslation();
  const list = useList();
  return (
    <>
      {in_game ? <span className="hf-small">{t("friends.inGame")}</span> : null}
      {in_common.length > 0 ? (
        <span className="hf-small board__muted">
          {t("friends.inCommon", { names: list(in_common) })}
        </span>
      ) : null}
    </>
  );
}
