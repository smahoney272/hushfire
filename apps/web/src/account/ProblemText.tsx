import { useTranslation } from "react-i18next";
import type { Problem } from "./problem";

/** Says what went wrong, to screen readers as soon as it appears. */
export function ProblemText({ id, problem }: { id: string; problem: Problem | null }) {
  const { t } = useTranslation();
  if (!problem) return null;
  const text =
    problem.reason === "wrong-code" && problem.triesLeft !== null
      ? t("account.problem.wrong-code-left", { count: problem.triesLeft })
      : t(`account.problem.${problem.reason}`);
  return (
    <p id={id} role="alert" className="board__problem">
      {text}
    </p>
  );
}
