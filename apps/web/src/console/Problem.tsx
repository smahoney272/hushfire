import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import type { ConsoleRefused } from "./generated/protocol";

interface ProblemProps {
  reason: ConsoleRefused;
  onRetry: () => void;
  /** Who can see the screen, unless it's only operators. */
  notAllowed?: string;
}

/** Why a console screen has nothing to show, and what to do about it. */
export function Problem({ reason, onRetry, notAllowed }: ProblemProps) {
  const { t } = useTranslation();
  return (
    <>
      <p role="alert" className="board__problem">
        {reason === "not-allowed" && notAllowed ? notAllowed : t(`console.problem.${reason}`)}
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
