import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { save } from "../shared/save";
import { usePageTitle } from "../shared/usePageTitle";
import { fetchCounts, type Answer } from "./api";
import { added, asCsv, rowOf, type Row } from "./counts";
import type { ConsoleRefused, MonthCount } from "./generated/protocol";
import { Problem } from "./Problem";
import "../board/board.css";
import "./console.css";

const parts = ["reports", "actions", "appeals", "referrals"] as const;

/** What was reported and decided in each month, for a transparency report (ADR 0176). */
export function CountsScreen() {
  const { t } = useTranslation();
  usePageTitle(t("console.counts.title"));
  const [counts, setCounts] = useState<MonthCount[]>();
  const [problem, setProblem] = useState<ConsoleRefused>();
  const take = useCallback((answer: Answer<MonthCount[]>) => {
    if (answer.ok) setCounts(answer.value);
    else setProblem(answer.refusal.reason);
  }, []);
  useEffect(() => {
    let live = true;
    void fetchCounts().then((answer) => {
      if (live) take(answer);
    });
    return () => {
      live = false;
    };
  }, [take]);
  return (
    <div className="board">
      <h1 className="hf-title">{t("console.counts.title")}</h1>
      <p>{t("console.counts.lead")}</p>
      {problem ? (
        <Problem
          reason={problem}
          onRetry={() => {
            setProblem(undefined);
            void fetchCounts().then(take);
          }}
        />
      ) : counts === undefined ? (
        <p role="status">{t("console.loading")}</p>
      ) : counts.length === 0 ? (
        <p>{t("console.counts.none")}</p>
      ) : (
        <Counts counts={counts} />
      )}
      <p>
        <Link to="/console" className="console__link">
          {t("console.back")}
        </Link>
      </p>
    </div>
  );
}

function Counts({ counts }: { counts: MonthCount[] }) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const months = [...new Set(counts.map(({ month }) => month))];
  const years = [...new Set(months.map((month) => month.slice(0, 4)))];
  const [period, setPeriod] = useState(months[0] ?? "");
  // A year is the start of each of its months.
  const chosen = counts.filter(({ month }) => month.startsWith(period));
  const rows = added(chosen.map((count) => rowOf(t, count)).filter((row) => row !== undefined));
  const hours = period.length > 4 && chosen.find(({ counted }) => counted === "hours");
  const said = (month: string) =>
    new Intl.DateTimeFormat([i18n.language, "en"], {
      month: "long",
      year: "numeric",
      timeZone: "UTC",
    }).format(new Date(`${month}-01T00:00:00Z`));
  return (
    <>
      <div className="board__field">
        <label htmlFor={`${id}-period`}>{t("console.counts.period")}</label>
        <select
          id={`${id}-period`}
          value={period}
          onChange={(event) => setPeriod(event.target.value)}
        >
          {months.map((month) => (
            <option key={month} value={month}>
              {said(month)}
            </option>
          ))}
          {years.map((year) => (
            <option key={year} value={year}>
              {t("console.counts.year", { year })}
            </option>
          ))}
        </select>
      </div>
      {parts.map((part) => (
        <Part
          key={part}
          title={t(`console.counts.${part}`)}
          rows={rows.filter((r) => r.part === part)}
        />
      ))}
      {hours ? <p>{t("console.counts.took", { count: hours.amount })}</p> : null}
      <p className="hf-small board__muted">{t("console.counts.care")}</p>
      <div className="board__buttons">
        <Button
          onClick={() => save(asCsv(t, counts), "text/csv;charset=utf-8", t("console.counts.file"))}
        >
          {t("console.counts.download")}
        </Button>
      </div>
    </>
  );
}

function Part({ title, rows }: { title: string; rows: Row[] }) {
  const { t, i18n } = useTranslation();
  const number = new Intl.NumberFormat([i18n.language, "en"]);
  return (
    <section className="console__part">
      <h2 className="hf-heading">{title}</h2>
      {rows.length === 0 ? (
        <p>{t("console.counts.nothing")}</p>
      ) : (
        <table className="console__counts" aria-label={title}>
          <thead>
            <tr>
              <th scope="col">{t("console.counts.column.what")}</th>
              <th scope="col">{t("console.counts.column.how")}</th>
              <th scope="col">{t("console.counts.column.amount")}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map(({ name, split, amount }) => (
              <tr key={`${name} ${split}`}>
                <th scope="row">{name}</th>
                <td>{split}</td>
                <td>{number.format(amount)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </section>
  );
}
