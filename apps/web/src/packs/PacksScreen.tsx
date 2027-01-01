import { Link } from "@tanstack/react-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { ConsoleRefused } from "../console/generated/protocol";
import { Problem } from "../console/Problem";
import { usePageTitle } from "../shared/usePageTitle";
import { packsAt } from "./api";
import { AskedPacks } from "./AskedPacks";
import { PackManager } from "./PackManager";
import { PublishersPart } from "./PublishersPart";
import "../board/board.css";

const everyones = packsAt<ConsoleRefused>("/api/console/packs");

/** Where an operator installs and removes game packs for the whole instance. */
export function PacksScreen() {
  const { t } = useTranslation();
  usePageTitle(t("packs.title"));
  // Counts what's installed from the queue, so the list is looked up again.
  const [installed, setInstalled] = useState(0);
  return (
    <div className="board">
      <h1 className="hf-title">{t("packs.title")}</h1>
      <p>{t("packs.lead")}</p>
      <AskedPacks onInstalled={() => setInstalled((n) => n + 1)} />
      <PackManager
        key={installed}
        packs={everyones}
        inSpace={false}
        explain={(reason) => t(`console.problem.${reason}`)}
        problem={(reason, retry) => <Problem reason={reason} onRetry={retry} />}
      />
      <PublishersPart />
      <div className="board__buttons">
        <Link to="/console" className="hf-button hf-button--secondary">
          {t("console.back")}
        </Link>
      </div>
    </div>
  );
}
