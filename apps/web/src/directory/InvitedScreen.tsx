import { Link, useNavigate, useParams } from "@tanstack/react-router";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAccount } from "../account/AccountProvider";
import { instance } from "../instance";
import { usePageTitle } from "../shared/usePageTitle";
import type { SpaceRefused } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import { followLink } from "./api";
import { NoDirectory } from "./NoDirectory";
import "../board/board.css";

/** What's at a game's link, `/games/$listing/invited/$invite`. */
export function InvitedRoute() {
  const { listing = "", invite = "" } = useParams({
    strict: false,
    select: (params: { listing?: string; invite?: string }) => params,
  });
  if (instance.rooms.online !== "public") return <NoDirectory />;
  return <InvitedScreen key={invite} listing={listing} invite={invite} />;
}

/** Takes someone who followed the link to the game's own page, or says it leads nowhere. */
function InvitedScreen({ listing, invite }: { listing: string; invite: string }) {
  const { t } = useTranslation();
  const { state } = useAccount();
  const navigate = useNavigate();
  const [problem, setProblem] = useState<SpaceRefused>();
  const { status } = state;
  usePageTitle(t("directory.invited.title"));
  const follow = useCallback(() => {
    void followLink(listing, invite).then((answer) => {
      // The link isn't left behind it, so nobody finds it by going back.
      if (answer.ok) void navigate({ to: "/games/$listing", params: { listing }, replace: true });
      else setProblem(answer.reason);
    });
  }, [listing, invite, navigate]);
  useEffect(() => {
    if (status === "signed-in") follow();
  }, [status, follow]);
  return (
    <div className="board">
      <h1 className="hf-title">{t("directory.invited.title")}</h1>
      {status === "off" ? <p>{t("account.off")}</p> : null}
      {status === "signed-out" ? (
        <>
          <p>{t("directory.invited.signIn")}</p>
          <div className="board__buttons">
            <Link to="/sign-in" className="hf-button hf-button--primary">
              {t("nav.signIn")}
            </Link>
          </div>
        </>
      ) : null}
      {problem === "not-found" ? (
        <p role="alert" className="board__problem">
          {t("directory.invited.gone")}
        </p>
      ) : problem ? (
        <SpaceProblem reason={problem} onRetry={follow} />
      ) : status === "signed-in" || status === "loading" ? (
        <p role="status">{t("spaces.loading")}</p>
      ) : null}
    </div>
  );
}
