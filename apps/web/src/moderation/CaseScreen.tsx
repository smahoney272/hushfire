import { Button, useAnnounce } from "@hushfire/ui";
import { Link, useParams } from "@tanstack/react-router";
import { useCallback, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useTableWords } from "../board/words";
import { useClaim } from "../board/useClaim";
import { usePageTitle } from "../shared/usePageTitle";
import { useWhen } from "../shared/useWhen";
import { ActForm } from "./ActForm";
import {
  act,
  allowName,
  claimCase,
  closeCase,
  fetchCase,
  holdCase,
  liftAction,
  openRecord,
  referCase,
  releaseCase,
  type Answer,
} from "./api";
import { EvidenceShown } from "./EvidenceShown";
import { namesBySeat, readEvidence } from "./evidence";
import { GameShown } from "./GameShown";
import type {
  CasePlace,
  CaseView,
  FullRecord,
  ModerationRefused,
  PastAction,
} from "./generated/protocol";
import { HandOver } from "./HandOver";
import { NameChecked } from "./NameChecked";
import { NamesHad } from "./NamesHad";
import { PassUp } from "./PassUp";
import { ReasonForm } from "./ReasonForm";
import { useFetched } from "./useFetched";
import "../board/board.css";
import "./moderation.css";

/** The reported messages nobody has taken down, with what they say. */
function useStillUp({ messages, reports }: CaseView) {
  const rooms = reports.flatMap(({ evidence }) => {
    const read = readEvidence(evidence);
    return read && "room" in read ? [read.room] : [];
  });
  const claimed = rooms.find(({ chat }) => chat?.claim);
  const inFull = useClaim(useTableWords(noNames, claimed?.room?.game).wording);
  return messages.map((id) => {
    const quoted = rooms.find(({ chat }) => chat?.message === id)?.chat;
    return { id, words: inFull(quoted?.words ?? "", quoted?.claim) };
  });
}
const noNames: string[] = [];

/** The page for one case. */
export function CaseRoute() {
  const id = useParams({
    strict: false,
    select: (params: { case?: string }) => params.case ?? "",
  });
  return <CaseScreen key={id} id={id} />;
}

/** One case: what was reported, what came before, and what to do about it. */
export function CaseScreen({ id }: { id: string }) {
  const { t } = useTranslation();
  usePageTitle(t("moderation.case.title"));
  const { value, problem, put, reload } = useFetched(useCallback(() => fetchCase(id), [id]));
  return (
    <div className="board">
      <h1 className="hf-title">{t("moderation.case.title")}</h1>
      <Back from={value?.acting_for ?? null} />
      {problem ? <p role="alert">{t(`moderation.problem.${problem}`)}</p> : null}
      {!value && !problem ? <p role="status">{t("moderation.loading")}</p> : null}
      {value && !problem ? <Shown id={id} view={value} put={put} reload={reload} /> : null}
    </div>
  );
}

/** Back to the cases this one is among: a space's, a group's, or the instance's. */
function Back({ from }: { from: CasePlace | null }) {
  const { t } = useTranslation();
  const className = "moderation__open";
  if (!from) {
    return (
      <Link to="/moderation" className={className}>
        {t("moderation.case.back")}
      </Link>
    );
  }
  const text = t("moderation.place.all", { name: from.name });
  return from.group ? (
    <Link to="/groups/$group/reports" params={{ group: from.id }} className={className}>
      {text}
    </Link>
  ) : (
    <Link to="/spaces/$space/reports" params={{ space: from.id }} className={className}>
      {text}
    </Link>
  );
}

interface ShownProps {
  id: string;
  view: CaseView;
  put: (view: CaseView) => void;
  reload: () => Promise<void>;
}

function Shown({ id, view, put, reload }: ShownProps) {
  const up = useStillUp(view);
  const { t } = useTranslation();
  const announce = useAnnounce();
  const when = useWhen();
  const headings = useId();
  const next = useRef<HTMLHeadingElement>(null);
  const [problem, setProblem] = useState<ModerationRefused>();
  const { row, reports, history, others, dismissed, decision } = view;
  const mine = row.mine && row.status === "claimed";

  /** Shows what a change left. What was pressed may be gone, so the focus goes to what's next. */
  const take = (answer: Answer<CaseView>, said: string): ModerationRefused | undefined => {
    if (!answer.ok) return answer.reason;
    put(answer.value);
    announce(said);
    next.current?.focus();
    return undefined;
  };

  return (
    <>
      <p>
        <strong>{t(`report.category.${row.category}`)}</strong>
      </p>
      {row.urgent ? <p className="moderation__urgent">{t("moderation.desk.urgent")}</p> : null}
      <p>
        {t("moderation.case.others", { count: others })}
        {others > 0 ? ` ${t("moderation.case.dismissed", { count: dismissed })}` : ""}
      </p>
      {reports.map((report, at) => (
        <EvidenceShown key={at} id={id} report={report} number={at + 1} />
      ))}

      {view.name ? (
        <NameChecked
          name={view.name}
          send={
            mine
              ? async (allow, reason) =>
                  take(await allowName(id, { allow, reason }), t("moderation.name.done"))
              : undefined
          }
        />
      ) : null}

      <section aria-labelledby={`${headings}-history`} className="moderation__case">
        <h2 id={`${headings}-history`} className="hf-heading">
          {t("moderation.case.history")}
        </h2>
        {history.length === 0 ? <p>{t("moderation.case.noHistory")}</p> : null}
        <ul className="moderation__list">
          {history.map((past) => (
            <li key={past.id} className="hf-paper">
              <Past
                past={past}
                onLifted={async () => {
                  announce(t("moderation.case.lifted"));
                  await reload();
                  next.current?.focus();
                }}
              />
            </li>
          ))}
        </ul>
      </section>

      <section aria-labelledby={`${headings}-next`} className="moderation__case">
        <h2 id={`${headings}-next`} ref={next} tabIndex={-1} className="hf-heading">
          {t("moderation.case.next")}
        </h2>
        <p>{t(mine ? "moderation.status.mine" : `moderation.status.${row.status}`)}</p>
        {problem ? (
          <p role="alert" className="board__problem">
            {t(`moderation.problem.${problem}`)}
          </p>
        ) : null}
        {decision ? (
          <>
            <p>
              {t(decision.acted ? "moderation.progress.acted" : "moderation.progress.nothing", {
                when: when(decision.at),
              })}
            </p>
            <blockquote className="moderation__words">{decision.reason}</blockquote>
          </>
        ) : null}
        {row.status !== "closed" && !mine ? (
          <>
            <p>{t("moderation.case.claimLead")}</p>
            {row.place && !view.acting_for ? (
              <p>{t("moderation.place.takes", { name: row.place.name })}</p>
            ) : null}
            <div className="board__buttons">
              <Button
                variant="primary"
                onClick={() => {
                  void claimCase(id).then((answer) =>
                    setProblem(take(answer, t("moderation.case.claimed"))),
                  );
                }}
              >
                {t(row.status === "open" ? "moderation.case.claim" : "moderation.case.takeOver")}
              </Button>
            </div>
          </>
        ) : null}
        {mine ? (
          <>
            <ActForm
              measures={view.measures}
              place={view.acting_for?.name}
              category={row.category}
              messages={up}
              send={async (acting) => take(await act(id, acting), t("moderation.act.done"))}
            />
            <Record id={id} view={view} />
            {/* Only someone with an account can be banned, and only they have names kept. */}
            {!view.acting_for && view.measures.includes("ban") ? <NamesHad id={id} /> : null}
            {view.acting_for ? <PassUp id={id} from={view.acting_for} /> : null}
            <h3 className="hf-subheading">{t("moderation.case.closeTitle")}</h3>
            <ReasonForm
              label={t("moderation.case.closeReason")}
              help={t("moderation.case.closeHelp")}
              go={t("moderation.case.close")}
              usual={t("moderation.case.closeUsual")}
              send={async (reason) =>
                take(await closeCase(id, reason), t("moderation.case.closed"))
              }
            />
            <div className="board__buttons">
              <Button
                onClick={() => {
                  void releaseCase(id).then((answer) =>
                    setProblem(take(answer, t("moderation.case.released"))),
                  );
                }}
              >
                {t("moderation.case.release")}
              </Button>
            </div>
          </>
        ) : null}
        {view.referrals ? (
          <HandOver
            id={id}
            referrals={view.referrals}
            refer={async (referring) =>
              take(await referCase(id, referring), t("moderation.handOver.recorded"))
            }
          />
        ) : null}
        {view.acting_for ? null : (
          <details className="board__more">
            <summary>{t("moderation.hold.title")}</summary>
            <p>{t(view.hold ? "moderation.hold.on" : "moderation.hold.off")}</p>
            <ReasonForm
              label={t("moderation.hold.reason")}
              help={t("moderation.hold.help")}
              go={t(view.hold ? "moderation.hold.stop" : "moderation.hold.start")}
              send={async (reason) =>
                take(await holdCase(id, { hold: !view.hold, reason }), t("moderation.hold.done"))
              }
            />
          </details>
        )}
      </section>
    </>
  );
}

/** Something done before, which can be ended early while it lasts. */
function Past({ past, onLifted }: { past: PastAction; onLifted: () => Promise<void> }) {
  const { t } = useTranslation();
  const when = useWhen();
  const { id, kind, place, reason, given, ends, lifted, here, active } = past;
  return (
    <>
      <p>
        <strong>{t(`moderation.measure.${kind}`)}</strong>
        {place ? ` · ${place}` : ""}
        {here ? ` · ${t("moderation.case.here")}` : ""}
      </p>
      <blockquote className="moderation__words">{reason}</blockquote>
      <p className="hf-small board__muted">
        {t("moderation.statement.given", { when: when(given) })}{" "}
        {lifted !== null
          ? t("moderation.statement.lifted", { when: when(lifted) })
          : ends !== null
            ? t("moderation.statement.ends", { when: when(ends) })
            : null}
      </p>
      {active && kind === "protective-hold" ? <p>{t("moderation.case.held")}</p> : null}
      {active ? (
        <details className="board__more">
          <summary>{t("moderation.case.lift", { what: t(`moderation.measure.${kind}`) })}</summary>
          <ReasonForm
            label={t("moderation.case.liftReason")}
            help={t("moderation.case.liftHelp")}
            go={t("moderation.case.liftGo")}
            send={async (why) => {
              const answer = await liftAction(id, why);
              if (!answer.ok) return answer.reason;
              await onLifted();
              return undefined;
            }}
          />
        </details>
      ) : null}
    </>
  );
}

/** Opening the whole game, as its Narrator saw it, once there's a reason to. */
function Record({ id, view }: { id: string; view: CaseView }) {
  const { t } = useTranslation();
  const [record, setRecord] = useState<FullRecord>();
  const evidence = view.reports
    .map((r) => readEvidence(r.evidence))
    .find((e) => e && "room" in e && e.room.screen);
  if (!evidence || !("room" in evidence)) return null;
  const { room } = evidence.room;
  return (
    <details className="board__more">
      <summary>{t("moderation.record.title")}</summary>
      {record ? (
        <GameShown screen={record.screen} names={namesBySeat(room)} game={room?.game} />
      ) : (
        <ReasonForm
          label={t("moderation.record.reason")}
          help={t("moderation.record.help")}
          go={t("moderation.record.go")}
          send={async (reason) => {
            const answer = await openRecord(id, reason);
            if (!answer.ok) return answer.reason;
            setRecord(answer.value);
            return undefined;
          }}
        />
      )}
    </details>
  );
}
