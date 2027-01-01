import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { instance } from "../instance";
import { setKeeps } from "./api";
import type { KeepsFor } from "./generated/protocol";
import type { SpaceNews } from "./News";
import { Part } from "./Part";
import { Sure } from "./Sure";
import type { Change } from "./usePlace";

/** What a space can choose from, in days. */
const lengths = [1, 7, 14, 30, 60, 90, 180, 365];

interface KeepingPartProps {
  at: string;
  now: KeepsFor;
  /** Whether they can change it. */
  changes: boolean;
  news: SpaceNews | undefined;
  change: Change;
}

/** How long a space keeps what's written in it, and how its games went (ADR 0177). */
export function KeepingPart({ at, now, changes, news, change }: KeepingPartProps) {
  const { t } = useTranslation();
  const { rooms } = instance;
  const [asking, setAsking] = useState<KeepsFor>();
  const id = useId();
  const chat = Math.min(now.chat ?? rooms.keep_chat_days, rooms.keep_chat_days);
  if (!changes)
    return (
      <Part at="keeping" news={news} title={t("spaces.keeping.title")}>
        <p>{t("spaces.keeping.chatNow", { count: chat })}</p>
        {now.games === null ? null : <p>{t("spaces.keeping.gamesNow", { count: now.games })}</p>}
      </Part>
    );
  const choose = (to: KeepsFor) => {
    setAsking(undefined);
    void change("keeping", () => setKeeps(at, to), t("spaces.keeping.changed"));
  };
  const chosen = asking ?? now;
  const fields = [
    {
      what: "chat",
      most: rooms.keep_chat_days,
      usual: t("spaces.keeping.usual", { count: rooms.keep_chat_days }),
      help: t("spaces.keeping.chatHelp"),
    },
    {
      what: "games",
      most: 366,
      usual: t("spaces.keeping.gamesUsual"),
      help: t("spaces.keeping.gamesHelp", { count: rooms.keep_minors_games_days }),
    },
  ] as const;
  return (
    <Part at="keeping" news={news} title={t("spaces.keeping.title")}>
      <p>{t("spaces.keeping.lead")}</p>
      {fields.map(({ what, most, usual, help }) => {
        // One set some other way is still shown.
        const own = now[what];
        const offered = lengths.filter((days) => days < most || days === own);
        if (own !== null && !offered.includes(own)) offered.push(own);
        offered.sort((a, b) => a - b);
        return (
          <div key={what} className="board__field">
            <label htmlFor={`${id}-${what}`}>{t(`spaces.keeping.${what}`)}</label>
            <p id={`${id}-${what}-help`} className="hf-small board__muted">
              {help}
            </p>
            <select
              id={`${id}-${what}`}
              value={chosen[what] ?? ""}
              aria-describedby={`${id}-${what}-help`}
              onChange={(event) => {
                const days = event.target.value === "" ? null : Number(event.target.value);
                const to = { ...now, [what]: days };
                // What's older is deleted at once, so it's asked again.
                if (days !== null && days < (own ?? Infinity)) setAsking(to);
                else choose(to);
              }}
            >
              <option value="">{usual}</option>
              {offered.map((days) => (
                <option key={days} value={days}>
                  {t("spaces.keeping.days", { count: days })}
                </option>
              ))}
            </select>
          </div>
        );
      })}
      {asking ? (
        <Sure
          lead={t("spaces.keeping.sureLead")}
          ask={t("spaces.keeping.go")}
          sure={t("spaces.keeping.sure")}
          onSure={() => choose(asking)}
        />
      ) : null}
    </Part>
  );
}
