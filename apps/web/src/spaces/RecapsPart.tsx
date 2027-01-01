import { Link } from "@tanstack/react-router";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { instance } from "../instance";
import { chooseRecaps } from "./api";
import type { Recaps } from "./generated/protocol";
import type { SpaceNews } from "./News";
import { Part } from "./Part";
import { Sure } from "./Sure";
import type { Change } from "./usePlace";

const choices: readonly Recaps[] = ["nobody", "players", "members", "anyone"];

interface RecapsPartProps {
  space: string;
  at: string;
  now: Recaps;
  /** Whether they can change it. */
  changes: boolean;
  news: SpaceNews | undefined;
  change: Change;
}

/** Looking back on the space's games, and choosing who can (ADR 0152). */
export function RecapsPart({ space, at, now, changes, news, change }: RecapsPartProps) {
  const { t } = useTranslation();
  const id = useId();
  const [asking, setAsking] = useState(false);
  const looksBack = now === "members" || now === "anyone";
  if (!changes && !looksBack) return null;
  const choose = (who: Recaps) => {
    setAsking(false);
    void change("recaps", () => chooseRecaps(at, who), t("spaces.recaps.changed"));
  };
  return (
    <Part at="recaps" news={news} title={t("recap.there.title")}>
      {looksBack ? (
        <div className="board__buttons">
          <Link
            to="/spaces/$space/games"
            params={{ space }}
            className="hf-button hf-button--secondary"
          >
            {t("spaces.recaps.open")}
          </Link>
        </div>
      ) : null}
      {changes ? (
        <div className="board__field">
          <label htmlFor={id}>{t("spaces.recaps.label")}</label>
          <p id={`${id}-help`} className="hf-small board__muted">
            {t("spaces.recaps.help", { days: instance.rooms.keep_minors_games_days })}
          </p>
          <select
            id={id}
            value={asking ? "nobody" : now}
            aria-describedby={`${id}-help`}
            onChange={(event) => {
              const who = choices.find((one) => one === event.target.value) ?? now;
              // What's been kept is deleted, so it's asked again.
              if (who === "nobody" && now !== "nobody") setAsking(true);
              else if (who === now) setAsking(false);
              else choose(who);
            }}
          >
            {choices.map((who) => (
              <option key={who} value={who}>
                {t(`spaces.recaps.who.${who}`)}
              </option>
            ))}
          </select>
          {asking ? (
            <Sure
              lead={t("spaces.recaps.stopLead")}
              ask={t("spaces.recaps.stop")}
              sure={t("spaces.recaps.stopSure")}
              onSure={() => choose("nobody")}
            />
          ) : null}
        </div>
      ) : null}
    </Part>
  );
}
