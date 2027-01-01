import { useTranslation } from "react-i18next";
import type { SeatId, Talked as Talk } from "../generated/protocol";

/** Who has talked with whom, the latest first. Everyone could see it at the time. */
export function Talked({
  talked,
  namesOf,
}: {
  talked: Talk[];
  namesOf: (seats: SeatId[]) => string;
}) {
  const { t } = useTranslation();
  if (talked.length === 0) return null;
  return (
    <details className="board__more">
      <summary>{t("side.talked.title")}</summary>
      <ol className="side__talked" reversed>
        {[...talked].reverse().map(({ day, seats, seconds }, n) => {
          const minutes = Math.round(seconds / 60);
          const long =
            minutes < 1 ? t("side.talked.short") : t("side.talked.minutes", { count: minutes });
          return (
            <li key={talked.length - n}>
              {day === undefined
                ? t("side.talked.who", { names: namesOf(seats), long })
                : t("side.talked.day", { day, names: namesOf(seats), long })}
            </li>
          );
        })}
      </ol>
    </details>
  );
}
