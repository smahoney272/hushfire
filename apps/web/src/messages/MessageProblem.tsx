import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import type { MessageRefused } from "../spaces/generated/protocol";

/** Why there's nothing to show, and what to do about it. */
export function MessageProblem({
  reason,
  onRetry,
}: {
  reason: MessageRefused;
  onRetry: () => void;
}) {
  const { t } = useTranslation();
  return (
    <>
      <p role="alert" className="board__problem">
        {t(`messages.problem.${reason}`)}
      </p>
      <div className="board__buttons">
        {reason === "signed-out" ? (
          <Link to="/sign-in" className="hf-button hf-button--primary">
            {t("nav.signIn")}
          </Link>
        ) : null}
        {reason === "unavailable" ? <Button onClick={onRetry}>{t("console.retry")}</Button> : null}
      </div>
    </>
  );
}
