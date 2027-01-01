import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { VoiceChoices } from "./choices";

interface VoiceSettingsProps {
  /** Whether the room has everyone hold to talk, so there's no choice. */
  held: boolean;
  choices: VoiceChoices;
  onChoose: (change: Partial<VoiceChoices>) => void;
}

/** Keys that do something else on every page. */
const taken = ["Escape", "Tab", "Enter", "Space"];

/** When someone's microphone is on, and how loud the table is behind a private talk. */
export function VoiceSettings({ held, choices, onChoose }: VoiceSettingsProps) {
  const { t } = useTranslation();
  const id = useId();
  const [asking, setAsking] = useState(false);
  const { key, behind } = choices;
  const hold = held || choices.hold;
  const percent = Math.round(behind * 100);
  return (
    <details className="board__more">
      <summary>{t("voice.settings")}</summary>
      <div className="voice__settings">
        {held ? null : (
          <>
            <label htmlFor={`${id}-when`}>{t("voice.when.label")}</label>
            <select
              id={`${id}-when`}
              value={hold ? "hold" : "open"}
              onChange={(event) => onChoose({ hold: event.target.value === "hold" })}
            >
              <option value="open">{t("voice.when.open")}</option>
              <option value="hold">{t("voice.when.hold")}</option>
            </select>
          </>
        )}
        {hold ? (
          <>
            <p className="hf-small board__muted">
              {key ? t("voice.key.now", { key: key.label }) : t("voice.key.none")}
            </p>
            <div className="board__buttons">
              <Button
                onClick={() => setAsking(true)}
                onBlur={() => setAsking(false)}
                onKeyDown={(event) => {
                  if (!asking || event.key === "Shift") return;
                  setAsking(false);
                  if (event.key === "Tab") return;
                  event.preventDefault();
                  if (taken.includes(event.code)) return;
                  const label = event.key.length === 1 ? event.key.toUpperCase() : event.code;
                  onChoose({ key: { code: event.code, label } });
                }}
              >
                {t(asking ? "voice.key.press" : key ? "voice.key.change" : "voice.key.choose")}
              </Button>
              {key ? (
                <Button onClick={() => onChoose({ key: undefined })}>{t("voice.key.stop")}</Button>
              ) : null}
            </div>
          </>
        ) : null}
        <label htmlFor={`${id}-behind`}>{t("voice.behind")}</label>
        <input
          id={`${id}-behind`}
          type="range"
          min={0}
          max={100}
          step={10}
          value={percent}
          aria-valuetext={t("voice.percent", { percent })}
          onChange={(event) => onChoose({ behind: Number(event.target.value) / 100 })}
        />
      </div>
    </details>
  );
}
