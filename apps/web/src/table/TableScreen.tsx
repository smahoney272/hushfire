import { StateGlyph } from "@hushfire/ui";
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import type { TableModel } from "./model";
import { sampleTable, type SampleTable } from "./sample";
import { TableViews } from "./TableViews";
import "./table.css";

/** The table views on made-up seats, to show them without a game. */
export function TableScreen({ table = sampleTable }: { table?: SampleTable }) {
  const { t } = useTranslation();
  usePageTitle(t("table.title"));

  const model = useMemo<TableModel>(
    () => ({
      you: table.you,
      seats: table.seats.map((s) => ({ ...s, status: t(`status.${s.state}`) })),
    }),
    [table, t],
  );
  const alive = table.seats.filter((s) => s.state !== "dead").length;
  const onBlock = table.seats.filter((s) => s.state === "on-the-block").length;

  return (
    <div className="table">
      <header className="table__head">
        <div>
          <p className="hf-label table__phase">
            {t("table.phase", { day: table.day, part: t(`table.parts.${table.part}`) })}
          </p>
          <h1 className="hf-title">{t("table.title")}</h1>
        </div>
        <p className="table__timer">
          <span className="hf-visually-hidden">{t("table.timer")}: </span>
          <span className="hf-timer">{table.timer}</span>
        </p>
      </header>
      <p className="hf-small table__notice">{t("table.sampleNotice")}</p>
      <TableViews
        model={model}
        selected={table.you}
        bar={
          <p className="hf-small table__summary">
            {t("table.summary", { seats: table.seats.length, alive, needed: table.votesNeeded })}
          </p>
        }
        centre={
          <>
            <span className="circle__fire-text">{t("table.fire")}</span>
            <span className="circle__fire-detail">
              <StateGlyph state="on-the-block" size={12} />{" "}
              {t("table.fireDetail", { count: onBlock })}
            </span>
          </>
        }
      />
    </div>
  );
}
