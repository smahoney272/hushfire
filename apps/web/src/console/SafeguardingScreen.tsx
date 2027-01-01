import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import { fetchSafeguarding, type Answer } from "./api";
import { ChecklistForm } from "./ChecklistForm";
import type { ConsoleRefused, ConsoleSafeguarding } from "./generated/protocol";
import { Problem } from "./Problem";
import { VettedPart } from "./VettedPart";
import "../board/board.css";
import "./console.css";

/** Where an operator puts in place what teens-only spaces need, and records who's been vetted. */
export function SafeguardingScreen() {
  const { t } = useTranslation();
  usePageTitle(t("console.safeguarding.title"));
  const [seen, setSeen] = useState<ConsoleSafeguarding>();
  const [unseen, setUnseen] = useState<ConsoleRefused>();

  const take = useCallback((answer: Answer<ConsoleSafeguarding>) => {
    if (answer.ok) setSeen(answer.value);
    setUnseen(answer.ok ? undefined : answer.refusal.reason);
  }, []);
  const load = useCallback(async () => take(await fetchSafeguarding()), [take]);
  useEffect(() => {
    let live = true;
    void fetchSafeguarding().then((answer) => {
      if (live) take(answer);
    });
    return () => {
      live = false;
    };
  }, [take]);

  return (
    <div className="board">
      <h1 className="hf-title">{t("console.safeguarding.title")}</h1>
      <p>{t("console.safeguarding.lead")}</p>
      {unseen ? (
        <Problem
          reason={unseen}
          onRetry={() => {
            setUnseen(undefined);
            void load();
          }}
        />
      ) : null}
      {!seen && !unseen ? <p role="status">{t("console.loading")}</p> : null}
      {seen && !unseen ? (
        <>
          <p>
            <strong>{t(`console.safeguarding.${stateOf(seen)}`)}</strong>
          </p>
          <ChecklistForm checklist={seen.checklist} onSaved={load} />
          <VettedPart vetted={seen.vetted} onChanged={load} />
          <div className="board__buttons">
            <Link to="/console/safety" className="hf-button hf-button--secondary">
              {t("console.change.safety")}
            </Link>
            <Link to="/console" className="hf-button hf-button--secondary">
              {t("console.back")}
            </Link>
          </div>
        </>
      ) : null}
    </div>
  );
}

function stateOf({ offered, ready }: ConsoleSafeguarding) {
  if (offered) return ready ? "offered" : "undone";
  return ready ? "ready" : "notReady";
}
