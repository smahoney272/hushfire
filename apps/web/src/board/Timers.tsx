import type { Name, PhaseTiming, Timing } from "@hushfire/engine";
import type { Action } from "@hushfire/engine/board";
import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Wording } from "../game/wording";

const presets = ["automated", "assisted", "manual"] as const;
type Preset = (typeof presets)[number];

/** How a preset times a phase, with the limit it has now or the pack's usual one. */
function preset(which: Preset, { timing, usual }: PhaseTiming): Timing {
  if (which === "manual") return { seconds: null, then: "wait" };
  return {
    seconds: timing.seconds ?? usual,
    then: which === "automated" ? "go-on" : "wait",
  };
}

type Choice = "go-on" | "wait" | "none";
const choices: Choice[] = ["go-on", "wait", "none"];
const choiceOf = ({ seconds, then }: Timing): Choice => (seconds === null ? "none" : then);

interface TimersProps {
  timers: PhaseTiming[];
  wording: Wording;
  act: (action: Action) => void;
}

/** How long each part of the game has, and what happens when that runs out. */
export function Timers({ timers, wording, act }: TimersProps) {
  const { t } = useTranslation();
  const set = (changed: [Name, Timing][]) =>
    act({ "set-timers": { timers: Object.fromEntries(changed) } });
  const inForce = presets.find((which) =>
    timers.every((timer) => choiceOf(preset(which, timer)) === choiceOf(timer.timing)),
  );
  return (
    <>
      <p className="hf-small board__muted">{t("board.timers.help")}</p>
      <div className="board__buttons" role="group" aria-label={t("board.timers.presets")}>
        {presets.map((which) => (
          <Button
            key={which}
            aria-pressed={which === inForce}
            onClick={() => set(timers.map((timer) => [timer.phase, preset(which, timer)]))}
          >
            {t(`board.timers.preset.${which}`)}
          </Button>
        ))}
      </div>
      {timers.map((timer) => {
        const { seconds, then } = timer.timing;
        return (
          <PhaseTimer
            // What's in force changed, so start again from it.
            key={`${timer.phase}-${seconds}-${then}`}
            timer={timer}
            name={wording.name("phase", timer.phase)}
            onSet={(timing) => set([[timer.phase, timing]])}
          />
        );
      })}
    </>
  );
}

interface PhaseTimerProps {
  timer: PhaseTiming;
  name: string;
  onSet: (timing: Timing) => void;
}

function PhaseTimer({ timer, name, onSet }: PhaseTimerProps) {
  const { timing, from, least, most, usual } = timer;
  const { t } = useTranslation();
  const id = useId();
  const [choice, setChoice] = useState(choiceOf(timing));
  const [seconds, setSeconds] = useState(String(timing.seconds ?? usual));
  const [wrong, setWrong] = useState(false);
  const save = () => {
    if (choice === "none") {
      onSet({ seconds: null, then: "wait" });
      return;
    }
    const limit = Number(seconds);
    const fits = Number.isInteger(limit) && limit >= least && limit <= most;
    setWrong(!fits);
    if (fits) onSet({ seconds: limit, then: choice });
  };
  return (
    <fieldset className="board__limit">
      <legend>{name}</legend>
      <p className="hf-small board__muted">{t(`board.timers.from.${from}`)}</p>
      <div className="board__field">
        <label htmlFor={`${id}-then`}>{t("board.timers.then")}</label>
        <select
          id={`${id}-then`}
          value={choice}
          onChange={(event) => setChoice(event.target.value as Choice)}
        >
          {choices.map((which) => (
            <option key={which} value={which}>
              {t(`board.timers.choice.${which}`)}
            </option>
          ))}
        </select>
      </div>
      {choice === "none" ? null : (
        <div className="board__field">
          <label htmlFor={`${id}-seconds`}>{t("board.timers.seconds")}</label>
          <input
            id={`${id}-seconds`}
            type="text"
            inputMode="numeric"
            autoComplete="off"
            value={seconds}
            aria-describedby={`${id}-limits`}
            aria-invalid={wrong}
            onChange={(event) => setSeconds(event.target.value.trim())}
          />
          <p
            id={`${id}-limits`}
            role={wrong ? "alert" : undefined}
            className={wrong ? "board__problem" : "hf-small board__muted"}
          >
            {t("board.timers.limits", { least, most })}
          </p>
        </div>
      )}
      <div className="board__buttons">
        <Button onClick={save}>{t("board.timers.save", { name })}</Button>
      </div>
    </fieldset>
  );
}
