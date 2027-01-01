import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useId, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { missing } from "../safety/published";
import { usePageTitle } from "../shared/usePageTitle";
import { useWhen } from "../shared/useWhen";
import { fetchDashboard, type Answer } from "./api";
import type { ConsoleRefused, Dashboard, Waiting } from "./generated/protocol";
import { Problem } from "./Problem";
import { UpdatePart } from "./UpdatePart";
import "../board/board.css";
import "./console.css";

/** What an operator sees first: what's waiting, how the server is, and how much it's used. */
export function DashboardScreen() {
  const { t } = useTranslation();
  usePageTitle(t("console.title"));
  const [seen, setSeen] = useState<Dashboard>();
  const [problem, setProblem] = useState<ConsoleRefused>();
  const [checked, setChecked] = useState(0);
  const when = useWhen();
  const id = useId();

  const take = useCallback((answer: Answer<Dashboard>) => {
    setSeen(answer.ok ? answer.value : undefined);
    setProblem(answer.ok ? undefined : answer.refusal.reason);
    setChecked(Date.now() / 1000);
  }, []);
  useEffect(() => {
    let live = true;
    void fetchDashboard().then((answer) => {
      if (live) take(answer);
    });
    return () => {
      live = false;
    };
  }, [take]);
  const again = () => void fetchDashboard().then(take);
  const untold = missing();

  return (
    <div className="board">
      <h1 className="hf-title">{t("console.title")}</h1>
      {problem ? <Problem reason={problem} onRetry={again} /> : null}
      {!seen && !problem ? <p role="status">{t("console.loading")}</p> : null}
      {seen ? (
        <>
          <section aria-labelledby={`${id}-waiting`} className="console__part">
            <h2 id={`${id}-waiting`} className="hf-heading">
              {t("console.waiting.title")}
            </h2>
            <dl className="console__facts">
              <Queue name={t("console.waiting.urgent")} queue={seen.urgent} />
              <Queue name={t("console.waiting.reports")} queue={seen.reports} />
              <Fact name={t("console.waiting.claimed")}>{seen.claimed}</Fact>
              <Queue name={t("console.waiting.appeals")} queue={seen.appeals} />
              <Fact name={t("console.waiting.ownerless")}>{seen.ownerless}</Fact>
              <Fact name={t("console.waiting.packs")}>{seen.packs}</Fact>
            </dl>
            <div className="board__buttons">
              <Link to="/moderation" className="hf-button hf-button--secondary">
                {t("console.waiting.go")}
              </Link>
              {seen.ownerless > 0 ? (
                <Link to="/console/spaces" className="hf-button hf-button--secondary">
                  {t("console.waiting.owners")}
                </Link>
              ) : null}
            </div>
          </section>
          <section aria-labelledby={`${id}-use`} className="console__part">
            <h2 id={`${id}-use`} className="hf-heading">
              {t("console.use.title")}
            </h2>
            <dl className="console__facts">
              <Fact name={t("console.use.people")}>{seen.usage.people}</Fact>
              <Fact name={t("console.use.games")}>{seen.usage.games}</Fact>
            </dl>
          </section>
          <section aria-labelledby={`${id}-server`} className="console__part">
            <h2 id={`${id}-server`} className="hf-heading">
              {t("console.server.title")}
            </h2>
            <dl className="console__facts">
              <Fact name={t("console.server.version")}>{seen.version}</Fact>
              <Fact name={t("console.server.database")}>{t("console.server.answers")}</Fact>
              <Fact name={t("console.server.valkey")}>
                {seen.valkey ? t("console.server.answers") : t("console.server.silent")}
              </Fact>
              {seen.mail === null ? null : (
                <Fact name={t("console.server.mail")}>
                  {seen.mail ? t("console.server.answers") : t("console.server.silent")}
                </Fact>
              )}
            </dl>
            <UpdatePart />
            {seen.valkey ? null : (
              <p className="board__problem">{t("console.server.silentMeans")}</p>
            )}
            {seen.mail === false ? (
              <p className="board__problem">{t("console.server.mailMeans")}</p>
            ) : null}
          </section>
          <p role="status">{t("console.checked", { when: when(checked) })}</p>
          <div className="board__buttons">
            <Button onClick={again}>{t("console.again")}</Button>
          </div>
          <section aria-labelledby={`${id}-change`} className="console__part">
            <h2 id={`${id}-change`} className="hf-heading">
              {t("console.change.title")}
            </h2>
            <div className="board__buttons">
              <Link to="/console/safety" className="hf-button hf-button--secondary">
                {t("console.change.safety")}
              </Link>
              <Link to="/console/safeguarding" className="hf-button hf-button--secondary">
                {t("console.safeguarding.title")}
              </Link>
              <Link to="/console/games" className="hf-button hf-button--secondary">
                {t("console.change.games")}
              </Link>
              <Link to="/console/packs" className="hf-button hf-button--secondary">
                {t("packs.title")}
              </Link>
              <Link to="/console/team" className="hf-button hf-button--secondary">
                {t("console.change.team")}
              </Link>
              <Link to="/console/notices" className="hf-button hf-button--secondary">
                {t("console.change.notices")}
              </Link>
              <Link to="/console/words" className="hf-button hf-button--secondary">
                {t("console.words.title")}
              </Link>
            </div>
            <Link to="/console/log" className="console__link">
              {t("console.log.title")}
            </Link>
            <Link to="/console/transparency" className="console__link">
              {t("console.counts.title")}
            </Link>
            {untold.length > 0 ? (
              <>
                <p>{t("console.change.missing")}</p>
                <ul>
                  {untold.map((key) => (
                    <li key={key}>{t(`safety.who.missingItem.${key}`)}</li>
                  ))}
                </ul>
              </>
            ) : null}
          </section>
        </>
      ) : null}
    </div>
  );
}

function Fact({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div>
      <dt>{name}</dt>
      <dd>{children}</dd>
    </div>
  );
}

/** How many of something are waiting, since when, and how many are late. */
function Queue({ name, queue }: { name: string; queue: Waiting }) {
  const { t } = useTranslation();
  const when = useWhen();
  return (
    <Fact name={name}>
      {queue.waiting}
      {queue.oldest === null ? null : (
        <span className="console__more">
          {t("console.waiting.oldest", { when: when(queue.oldest) })}
        </span>
      )}
      {queue.late > 0 ? (
        <strong className="console__more">
          {t("console.waiting.late", { count: queue.late })}
        </strong>
      ) : null}
    </Fact>
  );
}
