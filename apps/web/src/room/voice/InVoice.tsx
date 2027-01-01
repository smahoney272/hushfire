import { Button } from "@hushfire/ui";
import { useTranslation } from "react-i18next";
import type { Reported, VoiceMay, VoicePerson } from "../generated/protocol";
import { LOUDEST, type Levels } from "./choices";

interface InVoiceProps {
  person: VoicePerson;
  /** Whether it's this person themselves. */
  you: boolean;
  talking: boolean;
  /** Whether this person is in voice, so how loud the others are matters. */
  listening: boolean;
  levels: Levels;
  onLevels: (levels: Levels) => void;
  onReport: (about: Reported) => void;
  /** What the Narrator lets them do, and changing it, for whoever runs the game. */
  may?: { now: VoiceMay; change: (may: VoiceMay) => void } | undefined;
  /** Whether they may sign on camera, and changing it, for whoever runs the game or leads the room. */
  signs?: { now: boolean; change: (signs: boolean) => void } | undefined;
}

const allowed = ["talk", "listen", "nothing"] as const;

/** Someone in voice, and what this person can do about them for themselves. */
export function InVoice(props: InVoiceProps) {
  const { person, you, talking, listening, levels, onLevels, onReport, may, signs } = props;
  const { t } = useTranslation();
  const { id, name, seat } = person;
  const muted = levels.muted.includes(id);
  const percent = Math.round((levels.volumes[id] ?? 1) * 100);
  const sign = signs ? (
    <Button onClick={() => signs.change(!signs.now)}>
      {t(signs.now ? "voice.sign.stop" : "voice.sign.let", { name })}
    </Button>
  ) : null;
  const mute = () => {
    const others = levels.muted.filter((other) => other !== id);
    onLevels({ ...levels, muted: muted ? others : [...others, id] });
  };
  return (
    <li>
      <span>
        {you ? t("voice.you", { name }) : name}
        {talking ? <strong className="voice__talking"> · {t("voice.talking")}</strong> : null}
        {muted ? <span className="board__muted"> · {t("voice.mutedForYou")}</span> : null}
      </span>
      {you ? (
        sign
      ) : (
        <div className="voice__person">
          {listening ? (
            <>
              <Button
                onClick={mute}
                aria-label={t(muted ? "voice.unmuteOne" : "voice.muteOne", { name })}
              >
                {t(muted ? "voice.unmute" : "voice.mute")}
              </Button>
              <label className="voice__volume">
                <span>{t("voice.volume")}</span>
                <input
                  type="range"
                  min={0}
                  max={LOUDEST * 100}
                  step={10}
                  value={percent}
                  aria-label={t("voice.volumeOf", { name })}
                  aria-valuetext={t("voice.percent", { percent })}
                  onChange={(event) =>
                    onLevels({
                      ...levels,
                      volumes: { ...levels.volumes, [id]: Number(event.target.value) / 100 },
                    })
                  }
                />
              </label>
            </>
          ) : null}
          {may ? (
            <select
              aria-label={t("voice.may.label", { name })}
              value={may.now}
              onChange={(event) => may.change(event.target.value as VoiceMay)}
            >
              {allowed.map((value) => (
                <option key={value} value={value}>
                  {t(`voice.may.${value}`)}
                </option>
              ))}
            </select>
          ) : null}
          {sign}
          <Button
            aria-label={t("voice.reportOne", { name })}
            onClick={() => onReport(seat === undefined ? { person: id } : { seat })}
          >
            {t("voice.report")}
          </Button>
        </div>
      )}
    </li>
  );
}
