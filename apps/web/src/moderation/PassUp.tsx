import { useAnnounce } from "@hushfire/ui";
import { useNavigate } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { passUp } from "./api";
import type { CasePlace } from "./generated/protocol";
import { ReasonForm } from "./ReasonForm";

/** Passes a case in a space or a group to the level above, and goes back to the cases that are left. */
export function PassUp({ id, from }: { id: string; from: CasePlace }) {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const navigate = useNavigate();
  return (
    <details className="board__more">
      <summary>{t("moderation.up.title")}</summary>
      <p>{t(from.group ? "moderation.up.group" : "moderation.up.space")}</p>
      <ReasonForm
        label={t("moderation.up.reason")}
        help={t("moderation.up.help")}
        go={t("moderation.up.go")}
        send={async (reason) => {
          const answer = await passUp(id, reason);
          if (!answer.ok) return answer.reason;
          announce(t("moderation.up.done"));
          await (from.group
            ? navigate({ to: "/groups/$group/reports", params: { group: from.id } })
            : navigate({ to: "/spaces/$space/reports", params: { space: from.id } }));
          return undefined;
        }}
      />
    </details>
  );
}
