import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import type { SpaceRefused } from "./generated/protocol";

interface SpaceProblemProps {
  reason: SpaceRefused;
  onRetry: () => void;
  /** Leaves it, for someone who's a member and can't come in. */
  onLeave?: () => void;
}

/** Why there's nothing to show, and what to do about it. */
export function SpaceProblem({ reason, onRetry, onLeave }: SpaceProblemProps) {
  const { t } = useTranslation();
  return (
    <>
      <p role="alert" className="board__problem">
        {t(`spaces.problem.${reason}`)}
      </p>
      <div className="board__buttons">
        {reason === "signed-out" ? (
          <Link to="/sign-in" className="hf-button hf-button--primary">
            {t("nav.signIn")}
          </Link>
        ) : null}
        {reason === "unavailable" ? <Button onClick={onRetry}>{t("console.retry")}</Button> : null}
        {onLeave && (reason === "needs-role" || reason === "not-vetted") ? (
          <Button onClick={onLeave}>{t("spaces.waiting.leave")}</Button>
        ) : null}
      </div>
    </>
  );
}
