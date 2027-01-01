import { Button } from "@hushfire/ui";
import { useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { openTeamThread } from "./api";
import type { MessageRefused } from "./generated/protocol";

interface WriteAsTeamProps {
  /** Where the server has the space. */
  at: string;
  member: string;
  name: string;
}

/** Goes to what the space's moderators and a member wrote to each other (ADR 0141), or says why it can't. */
export function WriteAsTeam({ at, member, name }: WriteAsTeamProps) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const [problem, setProblem] = useState<MessageRefused>();
  const open = async () => {
    const answer = await openTeamThread(at, member);
    if ("reason" in answer) setProblem(answer.reason);
    else await navigate({ to: "/team-messages/$thread", params: { thread: answer.id } });
  };
  return (
    <>
      <div className="board__buttons">
        <Button aria-label={t("spaces.members.writeOne", { name })} onClick={() => void open()}>
          {t("spaces.members.write")}
        </Button>
      </div>
      {problem ? (
        <p role="alert" className="board__problem">
          {t(`messages.problem.${problem}`)}
        </p>
      ) : null}
    </>
  );
}
