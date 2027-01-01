import { Button } from "@hushfire/ui";
import { Link, useNavigate, useParams } from "@tanstack/react-router";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAccount } from "../account/AccountProvider";
import { clearReturnInvite, setReturnInvite } from "../account/returnRoom";
import { usePageTitle } from "../shared/usePageTitle";
import { fetchInvite, followInvite, type Answer } from "./api";
import type { InviteView, SpaceRefused } from "./generated/protocol";
import { NameForm } from "./NameForm";
import { SpaceProblem } from "./SpaceProblem";
import "../board/board.css";
import "./spaces.css";

/** What's at an invite link, `/join/$invite`. */
export function JoinRoute() {
  const invite = useParams({
    strict: false,
    select: (params: { invite?: string }) => params.invite ?? "",
  });
  return <JoinScreen key={invite} invite={invite} />;
}

function JoinScreen({ invite }: { invite: string }) {
  const { t } = useTranslation();
  const { state } = useAccount();
  usePageTitle(t("spaces.join.title"));
  return (
    <div className="board">
      {state.status === "signed-in" ? (
        <Invited invite={invite} />
      ) : (
        <>
          <h1 className="hf-title">{t("spaces.join.title")}</h1>
          {state.status === "loading" ? <p role="status">{t("spaces.loading")}</p> : null}
          {state.status === "off" ? <p>{t("account.off")}</p> : null}
          {state.status === "signed-out" ? (
            <>
              <p>{t("spaces.join.signIn")}</p>
              <div className="board__buttons">
                <Link
                  to="/sign-in"
                  className="hf-button hf-button--primary"
                  onClick={() => setReturnInvite(invite)}
                >
                  {t("nav.signIn")}
                </Link>
              </div>
            </>
          ) : null}
        </>
      )}
    </div>
  );
}

/** Where the link leads, for someone signed in. */
function Invited({ invite }: { invite: string }) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { state } = useAccount();
  const [found, setFound] = useState<Answer<InviteView>>();
  const load = useCallback(() => {
    void fetchInvite(invite).then(setFound);
  }, [invite]);
  useEffect(load, [load]);
  useEffect(() => clearReturnInvite(), []);

  if (!found?.ok) {
    return (
      <>
        <h1 className="hf-title">{t("spaces.join.title")}</h1>
        {found ? (
          found.reason === "not-found" ? (
            <p role="alert" className="board__problem">
              {t("spaces.join.noLink")}
            </p>
          ) : (
            <SpaceProblem reason={found.reason} onRetry={load} />
          )
        ) : (
          <p role="status">{t("spaces.loading")}</p>
        )}
      </>
    );
  }
  const { space, name, group, joined } = found.value;
  const profile = state.status === "signed-in" ? state.account.profile : undefined;
  if (group) return <InvitedToGroup invite={invite} space={name} group={group} joined={joined} />;
  return (
    <>
      <h1 className="hf-title">{t("spaces.join.to", { name })}</h1>
      {joined ? (
        <>
          <p>{t("spaces.join.already")}</p>
          <div className="board__buttons">
            <Link to="/spaces/$space" params={{ space }} className="hf-button hf-button--primary">
              {t("spaces.join.go")}
            </Link>
          </div>
        </>
      ) : (
        <>
          <p>{t("spaces.join.lead")}</p>
          <NameForm
            label={t("spaces.called.label")}
            help={t("spaces.called.help")}
            go={t("spaces.join.join")}
            now={profile?.name ?? ""}
            send={(called) => followInvite(invite, called)}
            onDone={(entered) =>
              void navigate({ to: "/spaces/$space", params: { space: entered.space } })
            }
          />
        </>
      )}
    </>
  );
}

interface InvitedToGroupProps {
  invite: string;
  /** What its space is called. */
  space: string;
  group: NonNullable<InviteView["group"]>;
  joined: boolean;
}

/** A group's link, for someone in its space. They have a name there already. */
function InvitedToGroup({ invite, space, group, joined }: InvitedToGroupProps) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const [problem, setProblem] = useState<SpaceRefused>();
  const [sending, setSending] = useState(false);
  const params = { group: group.id };
  const join = async () => {
    if (sending) return;
    setProblem(undefined);
    setSending(true);
    const entered = await followInvite(invite, null);
    setSending(false);
    if (entered.ok) void navigate({ to: "/groups/$group", params });
    else setProblem(entered.reason);
  };
  return (
    <>
      <h1 className="hf-title">{t("spaces.join.to", { name: group.name })}</h1>
      <p>{joined ? t("spaces.join.already") : t("spaces.join.group", { space })}</p>
      {problem ? (
        <p role="alert" className="board__problem">
          {t(`spaces.problem.${problem}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        {joined ? (
          <Link to="/groups/$group" params={params} className="hf-button hf-button--primary">
            {t("spaces.join.go")}
          </Link>
        ) : (
          <Button variant="primary" aria-disabled={sending} onClick={() => void join()}>
            {t("spaces.join.join")}
          </Button>
        )}
      </div>
    </>
  );
}
