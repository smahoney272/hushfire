import { Button } from "@hushfire/ui";
import { Link, useNavigate, useParams } from "@tanstack/react-router";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import { deletePlace, fetchGroup, groupAt, joinGroup, leavePlace, setJoining } from "./api";
import type { Joining } from "./generated/protocol";
import { BansPart } from "./BansPart";
import { GamesPart } from "./GamesPart";
import { InvitePart } from "./InvitePart";
import { JoiningChoice } from "./JoiningChoice";
import { Members } from "./Members";
import { MOST_IN_A_SPACE_NAME } from "./NameField";
import { Part } from "./Part";
import { RenamePlace } from "./RenamePlace";
import { sendPlaceReport } from "../report/api";
import { ReportThing } from "../report/ReportThing";
import { ReportsPart } from "./ReportsPart";
import { SpaceProblem } from "./SpaceProblem";
import { Sure } from "./Sure";
import { usePlace } from "./usePlace";
import "../board/board.css";
import "./spaces.css";

/** What's at `/groups/$group`. */
export function GroupRoute() {
  const group = useParams({
    strict: false,
    select: (params: { group?: string }) => params.group ?? "",
  });
  return <GroupScreen key={group} group={group} />;
}

/** A group, for the people in it and whoever runs its space. */
function GroupScreen({ group }: { group: string }) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const at = groupAt(group);
  const { view, news, load, change, ask } = usePlace(useCallback(() => fetchGroup(at), [at]));
  const shown = view?.ok ? view.value : undefined;
  const joined = shown?.members.some(({ id }) => id === shown.me) ?? false;
  const members = useRef<HTMLHeadingElement>(null);
  const joining = useRef(false);
  // The button they joined with is gone, so go to the people they're now among.
  useEffect(() => {
    if (joined && joining.current) members.current?.focus();
    joining.current = false;
  }, [joined]);
  usePageTitle(shown?.name ?? t("spaces.groups.one"));

  if (!shown) {
    return (
      <div className="board">
        <h1 className="hf-title">{t("spaces.groups.one")}</h1>
        {view && !view.ok ? (
          <SpaceProblem reason={view.reason} onRetry={load} />
        ) : (
          <p role="status">{t("spaces.loading")}</p>
        )}
      </div>
    );
  }
  const place = t("words.group");
  const join = async () => {
    joining.current = true;
    const answer = await joinGroup(at);
    // Said with the people in it, or beside the button if they couldn't.
    const said = t("spaces.groups.now", { name: shown.name });
    await change(answer.ok ? "members" : "join", () => Promise.resolve(answer), said);
  };
  const back = () => void navigate({ to: "/spaces/$space", params: { space: shown.space } });
  return (
    <div className="board">
      <h1 className="hf-title">{shown.name}</h1>
      <p>{t(`spaces.joining.is.${shown.joining}`)}</p>
      {joined ? null : (
        <Part at="join" news={news} title={t("spaces.groups.outside")}>
          <p>{t("spaces.groups.outsideLead")}</p>
          <div className="board__buttons">
            <Button variant="primary" onClick={() => void join()}>
              {t("spaces.join.join")}
            </Button>
          </div>
        </Part>
      )}
      {shown.manages_members && shown.joining === "by-link" ? (
        <InvitePart
          at={at}
          invite={shown.invite}
          help={t("spaces.groups.inviteHelp")}
          news={news}
          change={change}
        />
      ) : null}
      <GamesPart place={{ group }} view={shown} news={news} change={change} />
      <ReportsPart
        place={{ group }}
        waiting={shown.reports}
        readsLog={shown.reads_log}
        news={news}
      />
      <Members
        heading={members}
        at={at}
        view={shown}
        news={news}
        removeHelp={t(
          shown.joining === "open" ? "spaces.groups.removeHelp" : "spaces.members.removeHelp",
        )}
        change={change}
      />
      <BansPart bans={shown.bans} news={news} change={change} />
      {shown.changes_settings ? (
        <>
          <Part at="joining" news={news} title={t("spaces.joining.heading")}>
            <ChangeJoining
              key={shown.joining}
              now={shown.joining}
              onChange={(joining) =>
                void change("joining", () => setJoining(at, joining), t("spaces.joining.saved"))
              }
            />
          </Part>
          <Part at="name" news={news} title={t("spaces.groups.name")}>
            <RenamePlace
              key={shown.name}
              at={at}
              place={place}
              now={shown.name}
              help={t("spaces.groups.nameHelp", { count: MOST_IN_A_SPACE_NAME })}
              change={change}
            />
          </Part>
        </>
      ) : null}
      {joined ? (
        <ReportThing
          title={t("report.whole.title", { name: shown.name })}
          lead={t("report.whole.group", { name: shown.space_name })}
          send={(category, words) => sendPlaceReport(at, { category, words })}
        />
      ) : null}
      {joined ? (
        <Part at="leave" news={news} title={t("spaces.leave.title")}>
          <Sure
            lead={t(shown.joining === "open" ? "spaces.groups.leaveLead" : "spaces.leave.lead")}
            ask={t("spaces.leave.go", { place })}
            sure={t("spaces.leave.sure")}
            onSure={() => void ask("leave", () => leavePlace(at), back)}
          />
        </Part>
      ) : null}
      {shown.deletes ? (
        <Part at="delete" news={news} title={t("spaces.delete.title", { place })}>
          <Sure
            lead={t("spaces.delete.lead")}
            ask={t("spaces.delete.go")}
            sure={t("spaces.delete.sure", { name: shown.name })}
            onSure={() => void ask("delete", () => deletePlace(at), back)}
          />
        </Part>
      ) : null}
      <div className="board__buttons">
        <Link
          to="/spaces/$space"
          params={{ space: shown.space }}
          className="hf-button hf-button--secondary"
        >
          {t("spaces.groups.back", { name: shown.space_name })}
        </Link>
      </div>
    </div>
  );
}

/** Chooses how people get in, and saves it when asked, because it can show the group to everyone. */
function ChangeJoining({ now, onChange }: { now: Joining; onChange: (joining: Joining) => void }) {
  const { t } = useTranslation();
  const [chosen, setChosen] = useState(now);
  return (
    <form
      className="board__start"
      onSubmit={(event) => {
        event.preventDefault();
        onChange(chosen);
      }}
    >
      <JoiningChoice chosen={chosen} onChoose={setChosen} />
      <div className="board__buttons">
        <Button type="submit" aria-disabled={chosen === now}>
          {t("spaces.save")}
        </Button>
      </div>
    </form>
  );
}
