import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Marks, WatchAsk } from "../generated/protocol";
import type { Seated } from "./SeeMore";

interface PointOutProps {
  marks: Marks | undefined;
  seats: readonly Seated[];
  ask: (ask: WatchAsk) => void;
}

/** Points things out on someone's own overlays, for whoever talks over a stream (ADR 0167). */
export function PointOut({ marks = { seats: [], arrows: [] }, seats, ask }: PointOutProps) {
  const { t } = useTranslation();
  const id = useId();
  const [from, setFrom] = useState<number>();
  const [to, setTo] = useState<number>();
  if (seats.length === 0) return null;
  const nameOf = (which: number) => seats.find(({ seat }) => seat === which)?.name ?? "";
  const mark = (change: Partial<Marks>) => ask({ mark: { ...marks, ...change } });
  const ends = [
    ["from", from, setFrom],
    ["to", to, setTo],
  ] as const;
  const can = from !== undefined && to !== undefined && from !== to;
  return (
    <details className="board__more">
      <summary>{t("overlay.point.title")}</summary>
      <p>{t("overlay.point.help")}</p>
      <fieldset className="room__run-by">
        <legend className="hf-label">{t("overlay.point.seats")}</legend>
        {seats.map(({ seat, name }) => (
          <label key={seat} className="board__check">
            <input
              type="checkbox"
              checked={marks.seats.includes(seat)}
              onChange={({ target }) =>
                mark({
                  seats: target.checked
                    ? [...marks.seats, seat]
                    : marks.seats.filter((one) => one !== seat),
                })
              }
            />
            {name}
          </label>
        ))}
      </fieldset>
      {ends.map(([end, chosen, choose]) => (
        <div key={end} className="board__field">
          <label htmlFor={`${id}-${end}`}>{t(`overlay.point.${end}`)}</label>
          <select
            id={`${id}-${end}`}
            value={chosen ?? ""}
            onChange={({ target: { value } }) => choose(value === "" ? undefined : Number(value))}
          >
            <option value="">{t("overlay.point.choose")}</option>
            {seats.map(({ seat, name }) => (
              <option key={seat} value={seat}>
                {name}
              </option>
            ))}
          </select>
        </div>
      ))}
      <div className="board__buttons">
        <Button
          aria-disabled={!can}
          onClick={() => {
            if (can) mark({ arrows: [...marks.arrows, { from, to }] });
          }}
        >
          {t("overlay.point.draw")}
        </Button>
      </div>
      {marks.arrows.length > 0 ? (
        <ul className="room__people" aria-label={t("overlay.point.arrows")}>
          {marks.arrows.map((arrow) => {
            const names = { from: nameOf(arrow.from), to: nameOf(arrow.to) };
            return (
              <li key={`${arrow.from}-${arrow.to}`}>
                <span>{t("overlay.point.arrow", names)}</span>
                <Button
                  onClick={() => mark({ arrows: marks.arrows.filter((one) => one !== arrow) })}
                >
                  {t("overlay.point.remove", names)}
                </Button>
              </li>
            );
          })}
        </ul>
      ) : null}
      {marks.arrows.length > 0 || marks.seats.length > 0 ? (
        <div className="board__buttons">
          <Button onClick={() => mark({ seats: [], arrows: [] })}>
            {t("overlay.point.clear")}
          </Button>
        </div>
      ) : null}
    </details>
  );
}
