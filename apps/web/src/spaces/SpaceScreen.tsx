import { Link, useNavigate, useParams } from "@tanstack/react-router";
import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import { instance } from "../instance";
import { useInstanceNow } from "../instance/useInstanceNow";
import { usePageTitle } from "../shared/usePageTitle";
import { deletePlace, fetchSpace, leavePlace, renameMe, spaceAt } from "./api";
import { AskFriend } from "./AskFriend";
import { BansPart } from "./BansPart";
import { DiscordPart } from "./DiscordPart";
import { DiscordRolesPart } from "./DiscordRolesPart";
import { GamesPart } from "./GamesPart";
import { GroupsPart } from "./GroupsPart";
import { InvitePart } from "./InvitePart";
import { ListingPart } from "./ListingPart";
import { Members } from "./Members";
import { MOST_IN_A_SPACE_NAME } from "./NameField";
import { NameForm } from "./NameForm";
import { KeepingPart } from "./KeepingPart";
import { Part } from "./Part";
import { RenamePlace } from "./RenamePlace";
import { RecapsPart } from "./RecapsPart";
import { sendPlaceReport } from "../report/api";
import { ReportThing } from "../report/ReportThing";
import { ReportsPart } from "./ReportsPart";
import { RolesPart } from "./RolesPart";
import { SpaceProblem } from "./SpaceProblem";
import { Sure } from "./Sure";
import { usePlace } from "./usePlace";
import "../board/board.css";
import "./spaces.css";

/** What's at `/spaces/$space`. */
export function SpaceRoute() {
  const space = useParams({
    strict: false,
    select: (params: { space?: string }) => params.space ?? "",
  });
  return <SpaceScreen key={space} space={space} />;
}

/** A space, for its members: its groups, who's in it, and running it for whoever does. */
function SpaceScreen({ space }: { space: string }) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { safety } = useInstanceNow();
  const at = spaceAt(space);
  const { view, news, load, change, ask } = usePlace(useCallback(() => fetchSpace(at), [at]));
  const shown = view?.ok ? view.value : undefined;
  usePageTitle(shown?.name ?? t("spaces.space"));

  if (!shown) {
    return (
      <div className="board">
        <h1 className="hf-title">{t("spaces.space")}</h1>
        {view && !view.ok ? (
          <SpaceProblem
            reason={view.reason}
            onRetry={load}
            onLeave={() => {
              void leavePlace(at).then(({ ok }) => (ok ? navigate({ to: "/spaces" }) : load()));
            }}
          />
        ) : (
          <p role="status">{t("spaces.loading")}</p>
        )}
      </div>
    );
  }
  const place = t("words.space");
  const me = shown.members.find(({ id }) => id === shown.me);
  const toSpaces = () => void navigate({ to: "/spaces" });
  const toGroup = (group: string) => void navigate({ to: "/groups/$group", params: { group } });
  return (
    <div className="board">
      <h1 className="hf-title">{shown.name}</h1>
      <p>
        {shown.audience
          ? t("spaces.for", {
              audience: t(`room.audience.${shown.audience}`, { least: safety.minimum_age }),
            })
          : t("spaces.forNobody")}
      </p>
      {shown.manages_members ? (
        <InvitePart
          at={at}
          invite={shown.invite}
          help={t("spaces.invite.help")}
          news={news}
          change={change}
        />
      ) : null}
      <GamesPart place={{ space }} view={shown} news={news} change={change} />
      <ReportsPart
        place={{ space }}
        waiting={shown.reports}
        writes={shown.writes_as_team}
        readsLog={shown.reads_log}
        news={news}
      />
      <GroupsPart
        view={shown}
        news={news}
        onJoin={(group, asked) => void ask("groups", asked, () => toGroup(group))}
        onMade={toGroup}
      />
      <Members
        at={at}
        view={shown}
        news={news}
        removeHelp={t("spaces.members.removeHelp")}
        change={change}
      />
      <AskFriend view={shown} />
      <RolesPart at={at} view={shown} news={news} change={change} />
      <DiscordRolesPart at={at} view={shown} news={news} change={change} />
      <BansPart bans={shown.bans} news={news} change={change} />
      <Part at="me" news={news} title={t("spaces.called.title")}>
        <NameForm
          key={me?.name}
          label={t("spaces.called.label")}
          help={t("spaces.called.help")}
          go={t("spaces.save")}
          now={me?.name ?? ""}
          send={(name) => renameMe(at, name)}
          onDone={(_, name) => {
            void change(
              "me",
              () => Promise.resolve({ ok: true, value: null }),
              t("spaces.called.saved", { name }),
            );
          }}
        />
      </Part>
      {shown.changes_settings ? (
        <Part at="name" news={news} title={t("spaces.make.name")}>
          <RenamePlace
            key={shown.name}
            at={at}
            place={place}
            now={shown.name}
            help={t("spaces.make.nameHelp", { count: MOST_IN_A_SPACE_NAME })}
            change={change}
          />
        </Part>
      ) : null}
      {shown.changes_settings && instance.rooms.online === "public" ? (
        <ListingPart
          at={at}
          on={shown.lists_games}
          teens={shown.audience === "teens-only"}
          inFeed={
            instance.rooms.feed && shown.audience !== "teens-only" ? shown.in_feed : undefined
          }
          late={shown.late_hours}
          news={news}
          change={change}
        />
      ) : null}
      {shown.changes_settings && shown.lists_games && shown.on_discord !== null ? (
        <DiscordPart at={at} on={shown.on_discord} news={news} change={change} />
      ) : null}
      <RecapsPart
        space={space}
        at={at}
        now={shown.recaps}
        changes={shown.changes_settings}
        news={news}
        change={change}
      />
      <KeepingPart
        at={at}
        now={shown.keeps}
        changes={shown.changes_settings}
        news={news}
        change={change}
      />
      <ReportThing
        title={t("report.whole.title", { name: shown.name })}
        lead={t("report.whole.space")}
        send={(category, words) => sendPlaceReport(at, { category, words })}
      />
      <Part at="leave" news={news} title={t("spaces.leave.title")}>
        <Sure
          lead={t("spaces.leave.lead")}
          ask={t("spaces.leave.go", { place })}
          sure={t("spaces.leave.sure")}
          onSure={() => void ask("leave", () => leavePlace(at), toSpaces)}
        />
      </Part>
      {shown.deletes ? (
        <Part at="delete" news={news} title={t("spaces.delete.title", { place })}>
          <Sure
            lead={t("spaces.delete.leadSpace")}
            ask={t("spaces.delete.go")}
            sure={t("spaces.delete.sure", { name: shown.name })}
            onSure={() => void ask("delete", () => deletePlace(at), toSpaces)}
          />
        </Part>
      ) : null}
      <div className="board__buttons">
        <Link to="/spaces" className="hf-button hf-button--secondary">
          {t("spaces.back")}
        </Link>
      </div>
    </div>
  );
}
