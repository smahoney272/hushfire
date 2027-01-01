import { Button } from "@hushfire/ui";
import { useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { openConversation } from "./api";
import type { Addressing, MessageRefused } from "./generated/protocol";

/** Goes to the conversation with someone (ADR 0135), or says why there can't be one. */
export function WriteTo({ to, name }: { to: Addressing; name: string }) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const [problem, setProblem] = useState<MessageRefused>();
  const open = async () => {
    const answer = await openConversation(to);
    if ("reason" in answer) setProblem(answer.reason);
    else await navigate({ to: "/messages/$conversation", params: { conversation: answer.id } });
  };
  return (
    <>
      <Button aria-label={t("messages.writeTo", { name })} onClick={() => void open()}>
        {t("messages.write")}
      </Button>
      {problem ? (
        <p role="alert" className="board__problem">
          {t(`messages.problem.${problem}`)}
        </p>
      ) : null}
    </>
  );
}
