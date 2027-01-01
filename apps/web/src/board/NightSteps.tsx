import type { Checklist, DeathNews, NightAutomation } from "@hushfire/engine";
import { useId } from "react";
import { useTranslation } from "react-i18next";
import { ChangeNight } from "./ChangeNight";
import type { BoardTools } from "./NarratorBoard";

interface NightStepsProps {
  night: Checklist;
  tools: BoardTools;
}

const TELLINGS: readonly DeathNews[] = ["told", "checked", "by-hand"];

/** What the night does by itself, and what it leaves to the Narrator. */
function Automation({ now, act }: { now: NightAutomation; act: BoardTools["act"] }) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <details className="board__more">
      <summary>{t("board.night.automation.title")}</summary>
      <div className="board__field">
        <label className="board__check">
          <input
            type="checkbox"
            checked={now.plans}
            aria-describedby={`${id}-plans`}
            onChange={(event) => act({ "set-night": { plans: event.target.checked } })}
          />
          {t("board.night.automation.plans")}
        </label>
        <p id={`${id}-plans`} className="hf-small board__muted">
          {t("board.night.automation.plansHelp")}
        </p>
      </div>
      <div className="board__field">
        <label htmlFor={`${id}-deaths`}>{t("board.night.automation.deaths")}</label>
        <select
          id={`${id}-deaths`}
          value={now.deaths}
          aria-describedby={`${id}-deaths-help`}
          onChange={(event) => {
            const deaths = TELLINGS.find((one) => one === event.target.value);
            if (deaths) act({ "set-night": { deaths } });
          }}
        >
          {TELLINGS.map((one) => (
            <option key={one} value={one}>
              {t(`board.night.automation.${one}`)}
            </option>
          ))}
        </select>
        <p id={`${id}-deaths-help`} className="hf-small board__muted">
          {t("board.night.automation.deathsHelp")}
        </p>
      </div>
    </details>
  );
}

/** Tonight's order, and who to wake now. */
export function NightSteps({ night, tools: { players, wording, seatName, act } }: NightStepsProps) {
  const { t } = useTranslation();
  const pace = useId();
  const names = (roles: string[]) => wording.list(roles.map((role) => wording.name("role", role)));
  const open = night.slots.find((slot) => slot.state === "open");
  const awake = night.awake.filter((a) => a.role !== undefined).map((a) => seatName(a.seat));
  return (
    <>
      <ol className="board__steps" aria-label={t("board.night.steps")}>
        {night.slots.map((slot, i) => (
          <li
            key={i}
            data-state={slot.state}
            aria-current={slot.state === "open" ? "step" : undefined}
          >
            {slot.planning ? t("board.night.planning") : names(slot.roles)}
            <span className="hf-small board__muted">{t(`board.night.${slot.state}`)}</span>
          </li>
        ))}
      </ol>
      {open && !open.planning ? (
        <p className="hf-body-lg">
          {awake.length > 0
            ? t(`board.night.${players}.wake`, {
                role: names(open.roles),
                names: wording.list(awake),
              })
            : t(`board.night.${players}.nobody`, { role: names(open.roles) })}
        </p>
      ) : null}
      <ChangeNight night={night} names={names} act={act} />
      {night.automation ? <Automation now={night.automation} act={act} /> : null}
      {players === "online" && night.parallel !== undefined ? (
        <div className="board__field">
          <label className="board__check">
            <input
              type="checkbox"
              checked={night.parallel}
              aria-describedby={pace}
              onChange={(event) => act({ "set-pace": { parallel: event.target.checked } })}
            />
            {t("board.night.pace")}
          </label>
          <p id={pace} className="hf-small board__muted">
            {t("board.night.paceHelp")}
          </p>
        </div>
      ) : null}
    </>
  );
}
